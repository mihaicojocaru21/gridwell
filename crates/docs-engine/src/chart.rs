//! Charts: a chart part with its workbook, as Word writes them.
//!
//! {kind, group, title, legend, labels, grid, xtitle, ytitle, fmt, cats, series: [{name, vals, c, pts, o}], part}. `o` is the place a series had in the file.
//! Only read, for drawing: `auto` (the title has no words of its own), `flip`, `hole`, `lc` (colour of the labels), `fill` and `edge` of the whole.
//! Kinds that cannot be edited here have kind "other" and `group` saying what they are drawn as; their series may have `as`, `ax2` (second axis) and `x`, and `stack` says how their columns stand.
use crate::{props::{hex, place, Theme}, shapes::color, REL};
use ooxml::{Node, Package, Rel, Xml};
use serde_json::{json, Map, Value};

pub const URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const TYPE: &str = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";
const CHART: [&str; 12] = ["c:title", "c:autoTitleDeleted", "c:pivotFmts", "c:view3D", "c:floor", "c:sideWall", "c:backWall", "c:plotArea", "c:legend", "c:plotVisOnly", "c:dispBlanksAs", "c:extLst"];
const ROOT: [&str; 15] = ["c:date1904", "c:lang", "c:roundedCorners", "mc:AlternateContent", "c:style", "c:clrMapOvr", "c:pivotSource", "c:protection", "c:chart", "c:spPr", "c:txPr", "c:externalData", "c:printSettings", "c:userShapes", "c:extLst"];
const PLOT: [&str; 18] = ["c:barDir", "c:grouping", "c:varyColors", "c:ser", "c:dLbls", "c:gapWidth", "c:overlap", "c:serLines", "c:dropLines", "c:hiLowLines", "c:upDownBars", "c:marker", "c:smooth", "c:firstSliceAng", "c:holeSize", "c:axId", "c:axPos", "c:extLst"];
const SER: [&str; 18] = ["c:idx", "c:order", "c:tx", "c:spPr", "c:invertIfNegative", "c:pictureOptions", "c:marker", "c:explosion", "c:dPt", "c:dLbls", "c:trendline", "c:errBars", "c:cat", "c:val", "c:smooth", "c:shape", "c:bubble3D", "c:extLst"];
const AXIS: [&str; 7] = ["c:axId", "c:scaling", "c:delete", "c:axPos", "c:majorGridlines", "c:minorGridlines", "c:title"];

fn e(n: &str) -> Xml { Xml::new(n) }
fn v(n: &str, val: &str) -> Xml { e(n).with("val", val) }
fn list(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
fn text(v: &Value) -> &str { v.as_str().unwrap_or("") }
fn number(x: &Xml) -> Option<f64> { x.attr("val")?.parse().ok() }
fn local(n: &str) -> &str { n.split_once(':').map_or(n, |n| n.1) }
/// Equal, with nothing given counting as null. Numbers are compared exactly.
fn equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| equal(a, b)),
        (Value::Object(x), Value::Object(y)) => x.keys().chain(y.keys()).all(|k| equal(&a[k], &b[k])) && x.len().max(y.len()) < 5000,
        _ => a == b,
    }
}
fn cache(x: &Xml) -> Option<&Xml> { x.elements().find_map(|r| if r.name.ends_with("Ref") { r.elements().find(|c| c.name.ends_with("Cache")) } else if r.name.ends_with("Lit") { Some(r) } else { None }) }
fn points(x: Option<&Xml>) -> Vec<Option<String>> {
    let Some(c) = x.and_then(cache) else { return vec![] };
    // Categories in several levels show the innermost one.
    let pts = c.get("c:lvl").unwrap_or(c);
    let n = c.get("c:ptCount").and_then(number).map_or(0, |n| n.clamp(0.0, 5000.0) as usize).max(pts.all("c:pt").count().min(5000));
    let mut out = vec![None; n];
    for p in pts.all("c:pt") { if let Some(s) = p.attr("idx").and_then(|i| i.parse::<usize>().ok()).and_then(|i| out.get_mut(i)) { *s = p.get("c:v").map(Xml::content); } }
    // Dates are kept as days; people read them as dates.
    let f = c.get("c:formatCode").map(Xml::content).unwrap_or_default().to_lowercase();
    if f.contains('y') || f.contains("d/") || f.contains("d-") || f.contains("mmm") { for s in out.iter_mut().flatten() { if let Ok(d) = s.parse::<f64>() { *s = date(d); } } }
    out
}
fn date(days: f64) -> String {
    // Days since 1899-12-30, by the usual civil calendar arithmetic.
    let z = days as i64 - 25569 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:02}/{m:02}/{}", doy - (153 * mp + 2) / 5 + 1, yoe + era * 400 + i64::from(m <= 2))
}
fn title(x: Option<&Xml>) -> Option<String> {
    let t = x?.get("c:title")?;
    Some(t.at("c:tx/c:rich").map(|r| r.all("a:p").map(|p| p.all("a:r").filter_map(|r| r.get("a:t")).map(Xml::content).collect::<String>()).collect::<Vec<_>>().join(" ")).or_else(|| points(t.get("c:tx")).into_iter().flatten().next()).unwrap_or_default())
}
fn paint(p: &Xml, line: bool) -> Option<&Xml> { let l = || p.at("a:ln/a:solidFill"); if line { l() } else { p.get("a:solidFill").or_else(l) } }

pub fn read(p: &Package, part: &str, theme: &Theme) -> Option<Value> {
    let x = p.xml(part)?.ok()?;
    let c = x.get("c:chart")?;
    let area = c.get("c:plotArea")?;
    let kinds: Vec<&Xml> = area.elements().filter(|k| k.name.ends_with("Chart")).collect();
    let k = *kinds.first()?;
    let kind_of = |k: &Xml| match local(&k.name) { "barChart" | "bar3DChart" => if k.get("c:barDir").and_then(|d| d.attr("val")) == Some("bar") { "bar" } else { "column" }, "areaChart" | "area3DChart" => "area", "pieChart" | "pie3DChart" | "ofPieChart" => "pie", "doughnutChart" => "doughnut", "scatterChart" | "bubbleChart" => "scatter", _ => "line" };
    let kind = kind_of(k);
    let known = kinds.len() == 1 && matches!(local(&k.name), "barChart" | "lineChart" | "areaChart" | "pieChart" | "doughnutChart");
    let axes: Vec<&Xml> = area.elements().filter(|a| a.name.ends_with("Ax")).collect();
    let values: Vec<&Xml> = axes.iter().filter(|a| a.name == "c:valAx").copied().collect();
    let cat = axes.iter().find(|a| matches!(local(&a.name), "catAx" | "dateAx")).copied().or_else(|| values.first().copied().filter(|_| kind == "scatter"));
    let value = if kind == "scatter" { values.get(1) } else { values.first() }.copied();
    let second = values.get(1).filter(|_| kind != "scatter").and_then(|a| a.get("c:axId")?.attr("val"));
    let mut cats: Vec<String> = vec![];
    let mut series = vec![];
    for g in &kinds {
        let own = kind_of(g);
        let on_second = second.is_some_and(|id| g.all("c:axId").any(|a| a.attr("val") == Some(id)));
        for s in g.all("c:ser") {
            let c = points(s.get("c:cat"));
            if c.len() > cats.len() { cats = c.into_iter().map(Option::unwrap_or_default).collect(); }
            let nums = |x: Option<&Xml>| points(x).into_iter().map(|v| v.and_then(|v| v.parse::<f64>().ok())).collect::<Vec<_>>();
            let look = |x: &Xml| x.get("c:spPr").and_then(|p| paint(p, own == "line")).and_then(|f| f.elements().find_map(|c| color(c, theme)));
            let mut o = json!({ "name": s.get("c:tx").map(|t| points(Some(t)).into_iter().flatten().next().or_else(|| t.get("c:v").map(Xml::content)).unwrap_or_default()).unwrap_or_default(),
                "vals": nums(s.get("c:val").or_else(|| s.get("c:yVal"))), "o": series.len() });
            if let Some(c) = look(s) { o["c"] = c.into(); }
            let pts: Map<String, Value> = s.all("c:dPt").filter_map(|d| Some((d.get("c:idx")?.attr("val")?.to_string(), look(d)?.into()))).collect();
            if !pts.is_empty() { o["pts"] = pts.into(); }
            if !known { o["as"] = own.into(); if on_second { o["ax2"] = true.into(); } if own == "scatter" { o["x"] = json!(nums(s.get("c:xVal"))); if s.at("c:spPr/a:ln/a:noFill").is_some() { o["dots"] = true.into(); } } }
            series.push(o);
        }
    }
    // Labels belong to the whole chart or to each series.
    let shows = |n: &str| kinds.iter().flat_map(|k| k.elements().chain(k.all("c:ser").flat_map(|s| s.elements()))).any(|d| d.name == "c:dLbls" && d.get(n).is_some_and(|v| v.attr("val") != Some("0")));
    let group = match k.get("c:grouping").and_then(|g| g.attr("val")) { Some("stacked") => "stacked", Some("percentStacked") => "percent", _ => "clustered" };
    let mut o = json!({ "kind": if known { kind } else { "other" }, "group": if known { group } else { kind }, "cats": cats, "grid": value.is_some_and(|a| a.get("c:majorGridlines").is_some()), "part": part });
    let mut put = |k: &str, v: Option<String>| if let Some(v) = v { o[k] = v.into(); };
    // A title without words of its own shows the name of the only series.
    if let Some(t) = title(Some(c)) { if t.is_empty() { put("auto", Some("1".into())); } put("title", Some(if !t.is_empty() { t } else if series.len() == 1 { text(&series[0]["name"]).into() } else { "Chart title".into() })); }
    if !known && group != "clustered" { put("stack", Some(group.into())); }
    put("hole", k.get("c:holeSize").and_then(|h| h.attr("val")).map(Into::into));
    let sp = x.get("c:spPr");
    put("fill", sp.and_then(|p| p.get("a:solidFill")).and_then(|f| f.elements().find_map(|c| color(c, theme))));
    put("edge", sp.and_then(|p| p.at("a:ln/a:solidFill")).and_then(|f| f.elements().find_map(|c| color(c, theme))));
    if shows("c:showPercent") || shows("c:showVal") {
        let own = kinds.iter().flat_map(|k| k.all("c:ser").flat_map(|s| s.all("c:dLbls")).chain(k.all("c:dLbls"))).find_map(|d| d.at("c:txPr/a:p/a:pPr/a:defRPr/a:solidFill")).and_then(|f| f.elements().find_map(|c| color(c, theme)));
        put("lc", Some(own.unwrap_or_else(|| "#595959".into())));
    }
    put("legend", c.get("c:legend").map(|l| l.get("c:legendPos").and_then(|p| p.attr("val")).unwrap_or("r").into()));
    put("labels", if shows("c:showPercent") { Some("p".into()) } else if shows("c:showVal") { Some("v".into()) } else { None });
    if cat.and_then(|a| a.at("c:scaling/c:orientation")).and_then(|o| o.attr("val")) == Some("maxMin") { put("flip", Some("1".into())); }
    put("xtitle", title(cat));
    put("ytitle", title(value));
    put("fmt", value.and_then(|a| a.get("c:numFmt")).and_then(|f| f.attr("formatCode")).filter(|f| *f != "General").map(Into::into));
    o["series"] = series.into();
    Some(o)
}

fn col(mut i: usize) -> String { let mut s = String::new(); loop { s.insert(0, (b'A' + (i % 26) as u8) as char); if i < 26 { return s; } i = i / 26 - 1; } }
fn str_ref(f: &str, vals: &[&str]) -> Xml {
    let mut c = e("c:strCache").child(v("c:ptCount", &vals.len().to_string()));
    for (i, s) in vals.iter().enumerate() { c.push(e("c:pt").with("idx", &i.to_string()).child(e("c:v").text(s))); }
    e("c:strRef").child(e("c:f").text(f)).child(c)
}
fn title_xml(t: &str, size: &str) -> Xml {
    let words = |n: &str| e(n).with("sz", size).with("b", "0").child(grey());
    e("c:title").child(e("c:tx").child(e("c:rich").child(e("a:bodyPr")).child(e("a:lstStyle")).child(e("a:p").child(e("a:pPr").child(words("a:defRPr"))).child(e("a:r").child(words("a:rPr").with("lang", "en-GB")).child(e("a:t").text(t)))))).child(v("c:overlay", "0"))
}
/// The soft black that Word gives the words in a chart.
fn grey() -> Xml { e("a:solidFill").child(e("a:schemeClr").with("val", "tx1").child(v("a:lumMod", "65000")).child(v("a:lumOff", "35000"))) }
/// Gives a chart or an axis its title. The look of one that is there stays.
fn retitle(x: &mut Xml, t: Option<&str>, size: &str, order: &[&str]) {
    let old = x.get("c:title").cloned();
    x.remove("c:title");
    let Some(t) = t else { return };
    let new = title_xml(t, size);
    let mut out = old.unwrap_or_else(|| new.clone());
    let look = out.at("c:txPr/a:p/a:pPr").cloned();
    match out.get_mut("c:tx").and_then(|x| x.get_mut("c:rich")).filter(|r| r.at("a:p/a:r").is_some()) {
        Some(r) => {
            let mut p = r.get("a:p").cloned().unwrap_or_default();
            let mut run = p.get("a:r").cloned().unwrap_or_default();
            if let Some(w) = run.get_mut("a:t") { w.children = vec![Node::Text(t.into())]; }
            p.children.retain(|c| matches!(c, Node::Element(e) if e.name == "a:pPr"));
            p.push(run);
            r.remove("a:p");
            r.push(p);
        }
        None => {
            let mut tx = new.get("c:tx").cloned().unwrap_or_default();
            if let (Some(l), Some(p)) = (look, tx.get_mut("c:rich").and_then(|r| r.get_mut("a:p"))) { p.remove("a:pPr"); p.children.insert(0, Node::Element(l)); if let Some(r) = p.get_mut("a:r") { r.remove("a:rPr"); } }
            out.remove("c:tx");
            out.children.insert(0, Node::Element(tx));
        }
    }
    place_before(x, out, order);
}
fn ink(alpha: &str) -> Xml { e("c:spPr").child(e("a:ln").with("w", "9525").child(e("a:solidFill").child(e("a:schemeClr").with("val", "tx1").child(v("a:alpha", alpha))))) }
fn solid(c: &Value, i: usize) -> Xml {
    e("a:solidFill").child(match c.as_str().map(|c| c.trim_start_matches('#')).filter(|c| hex(c).is_some()) { Some(c) => e("a:srgbClr").with("val", &c.to_uppercase()), None => e("a:schemeClr").with("val", &format!("accent{}", i % 6 + 1)) })
}
/// Labels that lie on a colour are white.
fn labels(c: &Value) -> Xml {
    let mut d = e("c:dLbls");
    let kind = &c["labels"];
    if kind.is_string() && (is_round(c) || c["kind"] != "line" && c["group"] != "clustered") { d.push(e("c:txPr").child(e("a:bodyPr")).child(e("a:lstStyle")).child(e("a:p").child(e("a:pPr").child(e("a:defRPr").with("sz", "900").child(e("a:solidFill").child(v("a:schemeClr", "bg1"))))).child(e("a:endParaRPr").with("lang", "en-GB")))); }
    for k in ["c:showLegendKey", "c:showVal", "c:showCatName", "c:showSerName", "c:showPercent", "c:showBubbleSize"] { d.push(v(k, if k == "c:showVal" && kind == "v" || k == "c:showPercent" && kind == "p" { "1" } else { "0" })); }
    d
}
fn is_round(c: &Value) -> bool { matches!(text(&c["kind"]), "pie" | "doughnut") }
fn rows(c: &Value) -> usize { list(&c["series"]).iter().map(|s| list(&s["vals"]).len()).max().unwrap_or(0).max(list(&c["cats"]).len()) }
fn cats_xml(c: &Value) -> Xml {
    let n = rows(c);
    let cats: Vec<&str> = (0..n).map(|i| text(&c["cats"][i])).collect();
    e("c:cat").child(str_ref(&format!("Sheet1!$A$2:$A${}", n + 1), &cats))
}
fn series(c: &Value, i: usize) -> Xml {
    let (s, kind, n) = (&c["series"][i], text(&c["kind"]), rows(c));
    let (l, id, bar) = (col(i + 1), i.to_string(), matches!(kind, "column" | "bar"));
    let mut y = e("c:ser").child(v("c:idx", &id)).child(v("c:order", &id)).child(e("c:tx").child(str_ref(&format!("Sheet1!${l}$1"), &[text(&s["name"])])));
    let paper = || e("a:ln").with("w", "19050").child(e("a:solidFill").child(v("a:schemeClr", "bg1")));
    y.push(e("c:spPr").child(match kind {
        "line" => e("a:ln").with("w", "28575").with("cap", "rnd").child(solid(&s["c"], i)).child(e("a:round")),
        _ if is_round(c) => paper(),
        _ => solid(&s["c"], i),
    }));
    if bar { y.push(v("c:invertIfNegative", "0")); }
    if kind == "line" { y.push(e("c:marker").child(v("c:symbol", "none"))); }
    for k in 0..n {
        let own = &s["pts"][k.to_string()];
        if own.is_null() && !is_round(c) { continue; }
        let mut d = e("c:dPt").child(v("c:idx", &k.to_string()));
        if bar { d.push(v("c:invertIfNegative", "0")); }
        d.push(v("c:bubble3D", "0"));
        let mut sp = e("c:spPr").child(solid(own, k));
        if is_round(c) { sp.push(paper()); }
        y.push(d.child(sp));
    }
    y.push(labels(c));
    y.push(cats_xml(c));
    let mut q = e("c:numCache").child(e("c:formatCode").text(c["fmt"].as_str().unwrap_or("General"))).child(v("c:ptCount", &n.to_string()));
    for (k, val) in list(&s["vals"]).iter().enumerate() { if let Some(val) = val.as_f64() { q.push(e("c:pt").with("idx", &k.to_string()).child(e("c:v").text(&val.to_string()))); } }
    y.push(e("c:val").child(e("c:numRef").child(e("c:f").text(&format!("Sheet1!${l}$2:${l}${}", n + 1))).child(q)));
    if kind == "line" { y.push(v("c:smooth", "0")); }
    y
}
fn gridlines() -> Xml { let mut g = ink("15000"); g.name = "c:spPr".into(); e("c:majorGridlines").child(g) }
fn plot(c: &Value) -> Xml {
    let (kind, round) = (text(&c["kind"]), is_round(c));
    let bar = !matches!(kind, "line" | "area" | "pie" | "doughnut");
    let g = match text(&c["group"]) { "stacked" => "stacked", "percent" => "percentStacked", _ if bar => "clustered", _ => "standard" };
    let mut x = e(match kind { "line" => "c:lineChart", "area" => "c:areaChart", "pie" => "c:pieChart", "doughnut" => "c:doughnutChart", _ => "c:barChart" });
    if bar { x.push(v("c:barDir", if kind == "bar" { "bar" } else { "col" })); }
    if !round { x.push(v("c:grouping", g)); }
    x.push(v("c:varyColors", if round { "1" } else { "0" }));
    for i in 0..list(&c["series"]).len() { x.push(series(c, i)); }
    x.push(labels(c));
    if bar { x.push(v("c:gapWidth", if g == "clustered" { "219" } else { "150" })); x.push(v("c:overlap", if g == "clustered" { "-27" } else { "100" })); }
    if kind == "line" { x.push(v("c:marker", "1")); }
    if round { x.push(v("c:firstSliceAng", "0")); }
    if kind == "doughnut" { x.push(v("c:holeSize", "60")); }
    let area = e("c:plotArea").child(e("c:layout"));
    if round { return area.child(x); }
    for id in ["111111111", "222222222"] { x.push(v("c:axId", id)); }
    let flat = kind == "bar";
    let axis = |cat: bool| {
        let (tag, id, other) = if cat { ("c:catAx", "111111111", "222222222") } else { ("c:valAx", "222222222", "111111111") };
        let mut a = e(tag).child(v("c:axId", id)).child(e("c:scaling").child(v("c:orientation", "minMax"))).child(v("c:delete", "0")).child(v("c:axPos", if flat == cat { "l" } else { "b" }));
        if !cat && c["grid"] == true { a.push(gridlines()); }
        if let Some(t) = c[if cat { "xtitle" } else { "ytitle" }].as_str() { a.push(title_xml(t, "1000")); }
        a = a.child(e("c:numFmt").with("formatCode", if cat { "General" } else if g == "percentStacked" { "0%" } else { c["fmt"].as_str().unwrap_or("General") }).with("sourceLinked", "0")).child(v("c:majorTickMark", "none")).child(v("c:minorTickMark", "none")).child(v("c:tickLblPos", if cat { "low" } else { "nextTo" }));
        a.push(if cat { ink("25000") } else { e("c:spPr").child(e("a:ln").child(e("a:noFill"))) });
        a = a.child(v("c:crossAx", other)).child(v("c:crosses", "autoZero"));
        if cat { a.child(v("c:auto", "1")).child(v("c:lblAlgn", "ctr")).child(v("c:lblOffset", "100")).child(v("c:noMultiLvlLbl", "0")) } else { a.child(v("c:crossBetween", if kind == "area" { "midCat" } else { "between" })) }
    };
    area.child(x).child(axis(true)).child(axis(false))
}
/// Changes an existing plot of the same kind where the chart differs, so that looks set in Word stay.
fn change(area: &mut Xml, c: &Value, was: &Value) -> Option<()> {
    for (cat, key) in [(true, "xtitle"), (false, "ytitle")] {
        let Some(a) = area.elements_mut().find(|a| if cat { matches!(local(&a.name), "catAx" | "dateAx") } else { a.name == "c:valAx" }) else { continue };
        if !equal(&c[key], &was[key]) { retitle(a, c[key].as_str(), "1000", &AXIS); }
        if !cat && !equal(&c["grid"], &was["grid"]) { a.remove("c:majorGridlines"); if c["grid"] == true { place_before(a, gridlines(), &AXIS); } }
    }
    let k = area.elements_mut().find(|k| k.name.ends_with("Chart"))?;
    let old: Vec<Xml> = k.all("c:ser").cloned().collect();
    k.remove("c:ser");
    let mut next = old.iter().filter_map(|s| number(s.get("c:idx")?)).fold(-1.0, f64::max) as i64;
    let mut new = vec![];
    for (i, s) in list(&c["series"]).iter().enumerate() {
        let mut fresh = series(c, i);
        let from = s["o"].as_u64().map(|o| o as usize).filter(|o| !list(&c["series"])[..i].iter().any(|b| b["o"].as_u64() == Some(*o as u64)));
        let Some((mut y, w)) = from.and_then(|o| Some((old.get(o)?.clone(), &was["series"][o]))) else {
            next += 1;
            if let Some(x) = fresh.get_mut("c:idx") { x.set("val", &next.to_string()); }
            new.push(Node::Element(fresh)); continue;
        };
        let moved = s["o"].as_u64() != Some(i as u64) || rows(c) != rows(was);
        let mut take = |n: &str, on: bool| if on { y.remove(n); for x in fresh.all(n).cloned().collect::<Vec<_>>().into_iter().rev() { let at = y.children.iter().position(|c| matches!(c, Node::Element(e) if rank(&e.name, &SER) >= rank(n, &SER))).unwrap_or(y.children.len()); y.children.insert(at, Node::Element(x)); } };
        take("c:order", true);
        take("c:tx", moved || !equal(&s["name"], &w["name"]));
        take("c:cat", rows(c) != rows(was) || !equal(&c["cats"], &was["cats"]));
        take("c:val", moved || !equal(&s["vals"], &w["vals"]));
        take("c:spPr", !equal(&s["c"], &w["c"]));
        take("c:dPt", !equal(&s["pts"], &w["pts"]) || is_round(c) && rows(c) > rows(was));
        take("c:dLbls", !equal(&c["labels"], &was["labels"]));
        new.push(Node::Element(y));
    }
    let at = k.children.iter().position(|c| matches!(c, Node::Element(e) if rank(&e.name, &PLOT) > 3)).unwrap_or(k.children.len());
    k.children.splice(at..at, new);
    if !equal(&c["labels"], &was["labels"]) { place(k, labels(c), &PLOT); }
    Some(())
}
fn rank(n: &str, order: &[&str]) -> usize { order.iter().position(|o| *o == n).unwrap_or(usize::MAX) }
/// Places an element where everything not in `order` comes after it.
fn place_before(x: &mut Xml, el: Xml, order: &[&str]) {
    let at = x.children.iter().position(|c| matches!(c, Node::Element(e) if rank(&e.name, order) > rank(&el.name, order))).unwrap_or(x.children.len());
    x.children.insert(at, Node::Element(el));
}

fn cell_words(r: &str, t: &str) -> Xml { e("c").with("r", r).with("t", "inlineStr").child(e("is").child(e("t").with("xml:space", "preserve").text(t))) }
/// What a cell of the data sheet holds: names in the first row and column, numbers elsewhere.
fn cell(c: &Value, row: usize, k: usize) -> Option<Xml> {
    let r = format!("{}{}", col(k), row + 1);
    match (row, k) {
        (0, 0) => Some(cell_words(&r, " ")),
        (0, k) => c["series"][k - 1]["name"].as_str().map(|n| cell_words(&r, n)),
        (_, 0) => Some(cell_words(&r, text(&c["cats"][row - 1]))),
        _ => c["series"][k - 1]["vals"][row - 1].as_f64().map(|n| e("c").with("r", &r).child(e("v").text(&n.to_string()))),
    }
}
/// The workbook Word opens for "Edit data".
fn workbook(c: &Value) -> Option<Vec<u8>> {
    let (main, app) = ("http://schemas.openxmlformats.org/spreadsheetml/2006/main", "application/vnd.openxmlformats-officedocument.spreadsheetml");
    let mut p = Package::default();
    let mut data = e("sheetData");
    for r in 0..=rows(c) {
        let mut row = e("row").with("r", &(r + 1).to_string());
        for k in 0..=list(&c["series"]).len() { if let Some(x) = cell(c, r, k) { row.push(x); } }
        data.push(row);
    }
    p.set_xml("xl/worksheets/sheet1.xml", &e("worksheet").with("xmlns", main).child(data));
    p.set_xml("xl/workbook.xml", &e("workbook").with("xmlns", main).with("xmlns:r", R).child(e("sheets").child(e("sheet").with("name", "Sheet1").with("sheetId", "1").with("r:id", "rId1"))));
    p.set_default_type("rels", "application/vnd.openxmlformats-package.relationships+xml");
    p.set_default_type("xml", "application/xml");
    p.set_type("xl/workbook.xml", &format!("{app}.sheet.main+xml"));
    p.set_type("xl/worksheets/sheet1.xml", &format!("{app}.worksheet+xml"));
    p.add_rel("", &format!("{REL}officeDocument"), "xl/workbook.xml", false);
    p.add_rel("xl/workbook.xml", &format!("{REL}worksheet"), "xl/worksheets/sheet1.xml", false);
    p.to_bytes().ok()
}
/// Puts changed data into the workbook that is there, keeping its other sheets and looks. None when it is laid out in another way.
fn update(book: &[u8], x: &Xml, c: &Value, was: &Value) -> Option<Vec<u8>> {
    let k = x.at("c:chart/c:plotArea")?.elements().find(|k| k.name.ends_with("Chart"))?;
    // The chart has to use column A for the names of the rows and one column after the other for its series.
    for (i, s) in k.all("c:ser").enumerate() {
        let f = |n: &str| s.get(n).and_then(|t| t.elements().next()).and_then(|r| r.get("c:f")).map(Xml::content).unwrap_or_default().replace(['$', '\''], "");
        let l = col(i + 1);
        if f("c:tx") != format!("Sheet1!{l}1") || !f("c:val").starts_with(&format!("Sheet1!{l}2")) || !f("c:cat").starts_with("Sheet1!A2") { return None; }
    }
    let mut p = Package::from_bytes(book.to_vec()).ok()?;
    let main = p.rels("").into_iter().find(|r| r.kind.ends_with("/officeDocument"))?.target;
    let id = p.xml(&main)?.ok()?.get("sheets")?.elements().find(|s| s.attr("name") == Some("Sheet1"))?.attr("r:id")?.to_string();
    let sheet = p.rels(&main).into_iter().find(|r| r.id == id)?.target;
    let mut s = p.xml(&sheet)?.ok()?;
    s.remove("dimension");
    let data = s.get_mut("sheetData")?;
    let size = |c: &Value| (rows(c) + 1, list(&c["series"]).len() + 1);
    let ((h, w), (h0, w0)) = (size(c), size(was));
    for r in 0..h.max(h0) {
        for k in 0..w.max(w0) {
            let new = if r < h && k < w { cell(c, r, k) } else { None };
            // Series may have moved, so compare with what stood in the same cell.
            if r < h0 && k < w0 && (r, k) == (0, 0) || r < h0 && k < w0 && r < h && k < w && new == cell(was, r, k) { continue; }
            let (rn, name) = ((r + 1).to_string(), format!("{}{}", col(k), r + 1));
            if !data.elements().any(|e| e.attr("r") == Some(&rn)) {
                if new.is_none() { continue; }
                let at = data.elements().position(|e| e.attr("r").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| n > r + 1)).unwrap_or(data.elements().count());
                data.children.retain(|c| matches!(c, Node::Element(_)));
                data.children.insert(at, Node::Element(e("row").with("r", &rn)));
            }
            let row = data.elements_mut().find(|e| e.attr("r") == Some(&rn))?;
            row.unset("spans");
            row.children.retain(|c| matches!(c, Node::Element(_)));
            let style = row.elements().find(|e| e.attr("r") == Some(&name)).and_then(|e| e.attr("s")).map(String::from);
            row.children.retain(|c| !matches!(c, Node::Element(e) if e.attr("r") == Some(&name)));
            if let Some(mut n) = new {
                if let Some(s) = style { n.set("s", &s); }
                let place = |r: &str| { let l: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect(); (l.len(), l) };
                let at = row.elements().position(|e| e.attr("r").is_some_and(|r| place(r) > place(&name))).unwrap_or(row.children.len());
                row.children.insert(at, Node::Element(n));
            }
        }
    }
    p.set_xml(&sheet, &s);
    // Excel wants the names in a table to match the cells above its columns.
    for t in p.rels(&sheet).into_iter().filter(|r| r.kind.ends_with("/table")) {
        let mut x = p.xml(&t.target)?.ok()?;
        if !x.attr("ref")?.starts_with("A1:") { continue; }
        let area = format!("A1:{}{}", col(w - 1), h);
        x.set("ref", &area);
        if let Some(f) = x.get_mut("autoFilter") { f.set("ref", &area); }
        let cols = x.get_mut("tableColumns")?;
        let mut old: Vec<Xml> = cols.elements().cloned().collect();
        old.truncate(w);
        let mut names: Vec<String> = vec![];
        for k in 0..w {
            if old.len() <= k { old.push(e("tableColumn").with("id", &(1..).find(|i: &usize| !old.iter().any(|o| o.attr("id") == Some(&i.to_string())))?.to_string())); }
            if k > 0 { old[k].set("name", text(&c["series"][k - 1]["name"])); }
            let n = old[k].attr("name").unwrap_or("").to_lowercase();
            // A table cannot have two columns of one name or a column without one, so then the data goes into a new workbook.
            if n.is_empty() || names.contains(&n) { return None; }
            names.push(n);
        }
        cols.set("count", &w.to_string());
        cols.children = old.into_iter().map(Node::Element).collect();
        p.set_xml(&t.target, &x);
    }
    // A saved order of calculation may name cells that changed.
    let calc = p.rels(&main);
    if let Some(r) = calc.iter().find(|r| r.kind.ends_with("/calcChain")) {
        let gone = r.target.clone();
        p.parts.remove(&gone);
        let kept: Vec<Rel> = calc.iter().filter(|r| r.target != gone).cloned().collect();
        p.set_rels(&main, &kept);
        let mut types = p.xml("[Content_Types].xml")?.ok()?;
        types.children.retain(|c| !matches!(c, Node::Element(e) if e.attr("PartName") == Some(&format!("/{gone}"))));
        p.set_xml("[Content_Types].xml", &types);
    }
    p.to_bytes().ok()
}

/// A copy of a chart part with everything it needs of its own.
pub fn copy(p: &mut Package, from: &str) -> String {
    let to = p.free_name("word/charts/chart", ".xml");
    if let Some(b) = p.parts.get(from).cloned() { p.parts.insert(to.clone(), b); }
    p.set_type(&to, TYPE);
    let mut rels = p.rels(from);
    for r in rels.iter_mut().filter(|r| !r.external) {
        let Some(b) = p.parts.get(&r.target).cloned() else { continue };
        let (stem, ext) = r.target.rsplit_once('.').unwrap_or((&r.target, "bin"));
        let name = p.free_name(stem.trim_end_matches(|c: char| c.is_ascii_digit()), &format!(".{ext}"));
        let kind = p.xml("[Content_Types].xml").and_then(Result::ok).and_then(|t| t.elements().find(|o| o.attr("PartName") == Some(&format!("/{}", r.target))).and_then(|o| o.attr("ContentType").map(String::from)));
        p.parts.insert(name.clone(), b);
        if let Some(k) = kind { p.set_type(&name, &k); }
        r.target = name;
    }
    if !rels.is_empty() { p.set_rels(&to, &rels); }
    to
}
/// Writes the chart over its part (or a new one) and returns the part's name. What did not change stays as it is.
pub fn write(p: &mut Package, part: Option<&str>, c: &Value, theme: &Theme) -> String {
    let was = part.and_then(|n| read(p, n, theme)).unwrap_or_default();
    let differs = |k: &str| !equal(&c[k], &was[k]);
    if let Some(n) = part { if !["kind", "group", "title", "legend", "labels", "grid", "xtitle", "ytitle", "cats", "series"].iter().any(|k| differs(k)) { return n.into(); } }
    let name = part.map_or_else(|| { let n = p.free_name("word/charts/chart", ".xml"); p.set_type(&n, TYPE); n }, String::from);
    let small = Xml::parse(br#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="900"><a:solidFill><a:schemeClr val="tx1"><a:lumMod val="65000"/><a:lumOff val="35000"/></a:schemeClr></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang="en-GB"/></a:p></c:txPr>"#).unwrap_or_default();
    let before = p.xml(&name).and_then(Result::ok);
    let mut x = before.clone().unwrap_or_else(|| e("c:chartSpace").with("xmlns:c", URI).with("xmlns:a", A).with("xmlns:r", R).child(v("c:date1904", "0")).child(v("c:roundedCorners", "0")).child(e("c:chart")).child({ let mut s = ink("15000"); s.children.insert(0, Node::Element(e("a:solidFill").child(v("a:schemeClr", "bg1")))); s }).child(small));
    let Some(y) = x.get_mut("c:chart") else { return name };
    if differs("title") || before.is_none() {
        retitle(y, c["title"].as_str(), "1400", &CHART);
        place(y, v("c:autoTitleDeleted", if c["title"].is_string() { "0" } else { "1" }), &CHART);
    }
    if differs("legend") {
        y.remove("c:legend");
        if let Some(l) = c["legend"].as_str() { place(y, e("c:legend").child(v("c:legendPos", l)).child(v("c:overlay", "0")), &CHART); }
    }
    let data = differs("cats") || differs("series");
    if c["kind"] != "other" && ["kind", "group", "labels", "grid", "xtitle", "ytitle", "cats", "series"].iter().any(|k| differs(k)) {
        let mut area = y.get("c:plotArea").cloned();
        let kept = !differs("kind") && !differs("group") && area.as_mut().is_some_and(|a| change(a, c, &was).is_some());
        let area = area.filter(|_| kept).unwrap_or_else(|| { let mut n = plot(c); if let Some(s) = y.get("c:plotArea").and_then(|a| a.get("c:spPr")) { n.push(s.clone()); } n });
        place(y, area, &CHART);
        if y.get("c:plotVisOnly").is_none() { place(y, v("c:plotVisOnly", "1"), &CHART); place(y, v("c:dispBlanksAs", "gap"), &CHART); }
        // Colours alone leave the numbers alone.
        let numbers = |c: &Value| -> Value { list(&c["series"]).iter().map(|s| json!([s["name"], s["vals"]])).collect::<Vec<_>>().into() };
        if data && (differs("cats") || !equal(&numbers(c), &numbers(&was))) || before.is_none() {
            let mut rels = p.rels(&name);
            let old = rels.iter().find(|r| r.kind.ends_with("/package") && !r.external).map(|r| r.target.clone());
            let new = old.as_ref().and_then(|o| p.parts.get(o)).and_then(|b| update(b, before.as_ref()?, c, &was));
            match (old, new) {
                (Some(o), Some(b)) => { p.parts.insert(o, b); }
                (old, _) => if let Some(b) = workbook(c) {
                    let book = old.filter(|o| o.ends_with(".xlsx")).unwrap_or_else(|| p.free_name("word/embeddings/Microsoft_Excel_Worksheet", ".xlsx"));
                    p.set_default_type("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");
                    p.parts.insert(book.clone(), b);
                    let link = x.get("c:externalData").and_then(|d| d.attr("r:id")).unwrap_or("").to_string();
                    rels.retain(|r| r.id != link && !r.kind.ends_with("/package"));
                    let id = (1..).map(|i| format!("rId{i}")).find(|i| rels.iter().all(|r| r.id != *i)).unwrap_or_default();
                    rels.push(Rel { id: id.clone(), kind: format!("{REL}package"), target: book, external: false });
                    p.set_rels(&name, &rels);
                    place(&mut x, e("c:externalData").with("r:id", &id).child(v("c:autoUpdate", "0")), &ROOT);
                    // The names of cells follow the new workbook.
                    if let Some(k) = x.get_mut("c:chart").and_then(|c| c.get_mut("c:plotArea")).and_then(|a| a.elements_mut().find(|k| k.name.ends_with("Chart"))) {
                        for (i, s) in k.elements_mut().filter(|s| s.name == "c:ser").enumerate() { let mut f = series(c, i); for n in ["c:tx", "c:cat", "c:val"] { if let Some(new) = f.get_mut(n) { place(s, std::mem::take(new), &SER); } } }
                    }
                },
            }
        }
    }
    p.set_xml(&name, &x);
    name
}
