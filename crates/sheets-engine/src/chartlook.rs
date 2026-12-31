//! How a chart looks: colours, axes, labels and trendlines. Changes go into the chart's own XML, so that what
//! Excel or the user gave it stays.
use crate::carry::{child, child_mut, deep, each_mut, follow, local};
use crate::charts::{read, write_plain, PALETTE};
use crate::extras::blend;
use crate::parts::on;
use crate::structure::{Axis, Chart, ChartKind, Labels, Trend};
use crate::workbook::Workbook;
use ooxml::{Node, Package, Xml};
use std::collections::{BTreeMap, BTreeSet};

const MAIN: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

// The order the format asks for.
const SER: &[&str] = &["idx", "order", "tx", "spPr", "invertIfNegative", "pictureOptions", "marker", "explosion", "dPt", "dLbls", "trendline", "errBars", "cat", "xVal", "val", "yVal", "bubbleSize", "smooth", "shape", "extLst"];
const AXIS: &[&str] = &["axId", "scaling", "delete", "axPos", "majorGridlines", "minorGridlines", "title", "numFmt", "majorTickMark", "minorTickMark", "tickLblPos", "spPr", "txPr", "crossAx", "crosses", "crossesAt", "crossBetween", "auto", "lblAlgn", "lblOffset", "baseTimeUnit", "majorUnit", "majorTimeUnit", "minorUnit", "minorTimeUnit", "noMultiLvlLbl", "dispUnits", "extLst"];
const SCALE: &[&str] = &["logBase", "orientation", "max", "min", "extLst"];
const GROUP: &[&str] = &["barDir", "scatterStyle", "grouping", "varyColors", "ser", "dLbls", "gapWidth", "overlap", "serLines", "dropLines", "hiLowLines", "upDownBars", "marker", "smooth", "firstSliceAng", "holeSize", "axId", "extLst"];
const INNER: &[&str] = &["title", "autoTitleDeleted", "pivotFmts", "view3D", "floor", "sideWall", "backWall", "plotArea", "legend", "plotVisOnly", "dispBlanksAs", "showDLblsOverMax", "extLst"];
const SPACE: &[&str] = &["date1904", "lang", "roundedCorners", "AlternateContent", "style", "clrMapOvr", "pivotSource", "protection", "chart", "spPr", "txPr", "externalData", "printSettings", "userShapes", "extLst"];
const DLBLS: &[&str] = &["dLbl", "delete", "numFmt", "spPr", "txPr", "dLblPos", "showLegendKey", "showVal", "showCatName", "showSerName", "showPercent", "showBubbleSize", "separator", "showLeaderLines", "leaderLines", "extLst"];
const TREND: &[&str] = &["name", "spPr", "trendlineType", "order", "period", "forward", "backward", "intercept", "dispRSqr", "dispEq", "trendlineLbl", "extLst"];
const TITLE: &[&str] = &["tx", "layout", "overlay", "spPr", "txPr", "extLst"];
pub(crate) const SHAPE: &[&str] = &["xfrm", "custGeom", "prstGeom", "noFill", "solidFill", "gradFill", "blipFill", "pattFill", "grpFill", "ln", "effectLst", "effectDag", "scene3d", "sp3d", "extLst"];
pub(crate) const LINE: &[&str] = &["noFill", "solidFill", "gradFill", "pattFill", "prstDash", "custDash", "round", "bevel", "miter", "headEnd", "tailEnd", "extLst"];
const MARKER: &[&str] = &["symbol", "size", "spPr", "extLst"];
pub(crate) const FILLS: [&str; 6] = ["noFill", "solidFill", "gradFill", "blipFill", "pattFill", "grpFill"];

/// Puts a child at its place, over one of the same name.
fn put(x: &mut Xml, order: &[&str], e: Xml) {
    if let Some(old) = child_mut(x, local(&e)) { *old = e; return; }
    insert(x, order, e);
}
pub(crate) fn insert(x: &mut Xml, order: &[&str], e: Xml) {
    let rank = |e: &Xml| order.iter().position(|o| *o == local(e)).unwrap_or(order.len());
    let me = rank(&e);
    let at = x.children.iter().position(|c| matches!(c, Node::Element(o) if rank(o) > me)).unwrap_or(x.children.len());
    x.children.insert(at, Node::Element(e));
}
pub(crate) fn drop(x: &mut Xml, names: &[&str]) { x.children.retain(|c| !matches!(c, Node::Element(e) if names.contains(&local(e)))); }
/// The child of that name, made where it is missing.
pub(crate) fn have<'a>(x: &'a mut Xml, order: &[&str], name: &str) -> &'a mut Xml {
    let short = name.rsplit(':').next().unwrap_or(name);
    if child(x, short).is_none() { insert(x, order, Xml::new(name)); }
    child_mut(x, short).unwrap()
}
fn val(name: &str, v: &str) -> Xml { Xml::new(name).with("val", v) }
fn yes(name: &str, v: bool) -> Xml { val(name, if v { "1" } else { "0" }) }
pub(crate) fn solid(c: &str) -> Xml { Xml::new("a:solidFill").child(val("a:srgbClr", c)) }
fn number(x: Option<&Xml>) -> Option<f64> { x?.attr("val")?.parse().ok() }
fn is_round(k: ChartKind) -> bool { matches!(k, ChartKind::Pie | ChartKind::Doughnut) }

// ---- Colours ----

/// The colours of the theme by their short names. Without a file, those of a new workbook.
pub(crate) fn theme(p: Option<&Package>) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = [("dk1", "000000"), ("lt1", "FFFFFF"), ("dk2", "44546A"), ("lt2", "E7E6E6"), ("accent1", "4472C4"), ("accent2", "ED7D31"), ("accent3", "A5A5A5"), ("accent4", "FFC000"), ("accent5", "5B9BD5"), ("accent6", "70AD47")].map(|(a, b)| (a.to_string(), b.to_string())).into();
    let read = || { let p = p?; p.xml(&crate::carry::part_of(p, "/theme")?)?.ok() };
    if let Some(s) = read().as_ref().and_then(|x| deep(x, "clrScheme")) { for c in s.elements() { if let Some(v) = c.elements().next().and_then(|e| e.attr("lastClr").or(e.attr("val"))).filter(|v| v.len() == 6) { out.insert(local(c).into(), v.to_uppercase()); } } }
    out
}
fn solid_of(fill: &Xml, theme: &BTreeMap<String, String>) -> Option<String> {
    let c = fill.elements().next()?;
    let mut hex = match local(c) {
        "srgbClr" => c.attr("val")?.to_uppercase(), "sysClr" => c.attr("lastClr")?.to_uppercase(),
        "schemeClr" => theme.get(match c.attr("val")? { "tx1" => "dk1", "bg1" => "lt1", "tx2" => "dk2", "bg2" => "lt2", o => o })?.clone(), _ => return None,
    };
    // Lighter and darker shades of a colour of the theme.
    let part = |n: &str| child(c, n).and_then(|m| m.attr("val")?.parse::<f64>().ok()).map(|v| v / 100_000.0);
    if let Some(m) = part("lumMod") { hex = match part("lumOff") { Some(o) => blend(&blend(&hex, "000000", 1.0 - m), "FFFFFF", if m + o >= 1.0 && hex != "000000" { o } else { 0.0 }), None => blend(&hex, "000000", 1.0 - m) }; if hex == "000000" { if let Some(o) = part("lumOff") { hex = blend("000000", "FFFFFF", o); } } }
    if let Some(t) = part("shade") { hex = blend(&hex, "000000", 1.0 - t); }
    if let Some(t) = part("tint") { hex = blend(&hex, "FFFFFF", 1.0 - t); }
    Some(hex)
}
/// The colour that a shape is filled with, or the first one of a gradient.
pub(crate) fn fill_of(x: Option<&Xml>, theme: &BTreeMap<String, String>) -> Option<String> {
    let x = x?;
    if let Some(f) = child(x, "solidFill") { return solid_of(f, theme); }
    solid_of(follow(x, "gradFill/gsLst/gs")?, theme)
}
fn paint(x: &mut Xml, order: &[&str], c: &str) { drop(x, &FILLS); insert(x, order, solid(c)); }

/// The colour of a series, from the place where its kind keeps it.
fn ser_color(s: &Xml, kind: ChartKind, theme: &BTreeMap<String, String>) -> Option<String> {
    match kind {
        ChartKind::Line => fill_of(follow(s, "spPr/ln"), theme),
        ChartKind::Scatter => fill_of(follow(s, "marker/spPr"), theme).or_else(|| fill_of(follow(s, "spPr/ln"), theme)),
        _ => fill_of(child(s, "spPr"), theme),
    }
}
fn paint_ser(s: &mut Xml, kind: ChartKind, c: &str) {
    match kind {
        ChartKind::Line => {
            let l = have(have(s, SER, "c:spPr"), SHAPE, "a:ln");
            if l.attr("w").is_none() { l.set("w", "28575"); }
            paint(l, LINE, c);
            if let Some(p) = child_mut(s, "marker").and_then(|m| child_mut(m, "spPr")) { if FILLS[1..].iter().any(|f| child(p, f).is_some()) { paint(p, SHAPE, c); } if let Some(l) = child_mut(p, "ln").filter(|l| child(l, "noFill").is_none()) { paint(l, LINE, c); } }
        }
        ChartKind::Scatter => {
            let p = have(have(s, SER, "c:marker"), MARKER, "c:spPr");
            paint(p, SHAPE, c);
            if let Some(l) = child_mut(p, "ln").filter(|l| child(l, "noFill").is_none()) { paint(l, LINE, c); }
            if let Some(l) = child_mut(s, "spPr").and_then(|p| child_mut(p, "ln")).filter(|l| child(l, "noFill").is_none()) { paint(l, LINE, c); }
        }
        _ => paint(have(s, SER, "c:spPr"), SHAPE, c),
    }
}

// ---- Finding the parts of a chart ----

fn plot_mut(x: &mut Xml) -> Option<&mut Xml> { child_mut(child_mut(x, "chart")?, "plotArea") }
/// The series in the order of the model: as they stand, or by their number in a combined chart.
fn series_places(plot: &Xml, combo: bool) -> Vec<(usize, usize)> {
    let mut l: Vec<(u32, usize, usize)> = Vec::new();
    for (g, group) in plot.elements().enumerate().filter(|g| local(g.1).ends_with("Chart")) { for (s, one) in group.elements().enumerate().filter(|s| local(s.1) == "ser") { l.push((child(one, "order").and_then(|o| o.attr("val")?.parse().ok()).unwrap_or(0), g, s)); } }
    if combo { l.sort_by_key(|x| x.0); }
    l.into_iter().map(|x| (x.1, x.2)).collect()
}
fn each_series(x: &mut Xml, combo: bool, f: &mut dyn FnMut(usize, &mut Xml)) {
    let Some(plot) = plot_mut(x) else { return };
    for (i, (g, s)) in series_places(plot, combo).into_iter().enumerate() { if let Some(e) = plot.elements_mut().nth(g).and_then(|g| g.elements_mut().nth(s)) { f(i, e); } }
}
fn ids(g: &Xml) -> Vec<String> { g.elements().filter(|e| local(e) == "axId").filter_map(|e| e.attr("val").map(String::from)).collect() }
/// The pairs of axes that the groups stand on, the first pair first.
pub(crate) fn pairs(plot: &Xml) -> Vec<Vec<String>> {
    let mut l: Vec<Vec<String>> = Vec::new();
    for g in plot.elements().filter(|e| local(e).ends_with("Chart")) { let i = ids(g); if !l.contains(&i) { l.push(i); } }
    let at = |pair: &[String], cat: bool| plot.elements().find(|e| if cat { matches!(local(e), "catAx" | "dateAx") } else { local(e) == "valAx" } && child(e, "axId").and_then(|i| i.attr("val")).is_some_and(|i| pair.iter().any(|p| p == i)));
    // The second pair has a hidden category axis, or its values at the far side.
    let second = |p: &[String]| at(p, false).is_some_and(|a| child(a, "crosses").and_then(|c| c.attr("val")) == Some("max")) || at(p, true).and_then(|a| child(a, "delete")).is_some_and(|d| on(d.attr("val")));
    if l.len() == 2 && second(&l[0]) && !second(&l[1]) { l.swap(0, 1); }
    l
}
/// Where the horizontal, the vertical and the second vertical axis stand among the children of the plot.
pub(crate) fn axis_places(plot: &Xml, kind: ChartKind) -> [Option<usize>; 3] {
    let p = pairs(plot);
    let find = |pair: Option<&Vec<String>>, names: &[&str], n: usize| pair.and_then(|pair| plot.elements().enumerate().filter(|(_, e)| names.contains(&local(e)) && child(e, "axId").and_then(|i| i.attr("val")).is_some_and(|i| pair.iter().any(|p| p == i))).nth(n)).map(|x| x.0);
    if kind == ChartKind::Scatter { return [find(p.first(), &["valAx"], 0), find(p.first(), &["valAx"], 1), None]; }
    [find(p.first(), &["catAx", "dateAx"], 0), find(p.first(), &["valAx"], 0), find(p.get(1), &["valAx"], 0)]
}

// ---- Reading ----

fn shows(l: &Xml) -> bool { ["showVal", "showPercent", "showCatName", "showSerName"].iter().any(|k| told(l, k)) }
fn told(l: &Xml, k: &str) -> bool { child(l, k).is_some_and(|x| x.attr("val").is_none() || on(x.attr("val"))) }

/// Fills in the looks of a chart whose kind and cells are known.
pub(crate) fn read_look(x: &Xml, wb: &Workbook, ch: &mut Chart, count: usize, points: usize) {
    let Some(plot) = follow(x, "chart/plotArea") else { return };
    let theme = &wb.theme;
    let (combo, round) = (ch.kind == ChartKind::Combo, is_round(ch.kind));
    let groups: Vec<&Xml> = plot.elements().collect();
    let sers: Vec<(&Xml, &Xml)> = series_places(plot, combo).into_iter().filter_map(|(g, s)| Some((groups[g], groups[g].elements().nth(s)?))).collect();
    let kinds: Vec<ChartKind> = (0..sers.len()).map(|i| ch.part(i).map_or(ch.kind, |p| p.kind)).collect();
    let kind_at = |i: usize| kinds[i];
    let accent = |i: usize| theme.get(&format!("accent{}", i % 6 + 1)).cloned();
    let mut set = |i: usize, c: Option<String>| if let Some(c) = c.or_else(|| accent(i)) { if c != PALETTE[i % PALETTE.len()] { ch.colors.insert(i as u32, c); } };
    if round {
        let dots: BTreeMap<usize, &Xml> = sers.first().map(|s| s.1.elements().filter(|e| local(e) == "dPt").filter_map(|d| Some((child(d, "idx")?.attr("val")?.parse().ok()?, d))).collect()).unwrap_or_default();
        for i in 0..points.min(200) { set(i, dots.get(&i).and_then(|d| fill_of(child(d, "spPr"), theme))); }
    } else { for (i, s) in sers.iter().enumerate().take(count) { set(i, ser_color(s.1, kind_at(i), theme)); } }
    // Labels: which series have them, and what they say.
    let labels: Vec<Option<&Xml>> = sers.iter().map(|(g, s)| child(s, "dLbls").or_else(|| child(g, "dLbls")).filter(|l| !told(l, "delete") && shows(l))).collect();
    if let Some(l) = labels.iter().flatten().next() {
        ch.labels = true;
        if labels.iter().any(Option::is_none) { ch.labelled = labels.iter().enumerate().filter(|l| l.1.is_some()).map(|l| l.0 as u32).collect(); }
        let place = child(l, "dLblPos").and_then(|p| p.attr("val")).unwrap_or("").to_string();
        let code = child(l, "numFmt").filter(|n| !on(n.attr("sourceLinked"))).and_then(|n| n.attr("formatCode")).filter(|c| !(round && *c == "0%") && *c != "General").map(String::from);
        ch.label = Labels { value: told(l, "showVal"), percent: told(l, "showPercent"), name: told(l, "showCatName"), series: told(l, "showSerName"), place, num: code };
        let l = &mut ch.label;
        // The usual content counts as not set.
        if !l.name && !l.series && (l.value, l.percent) == (!round, round) { (l.value, l.percent) = (false, false); }
    }
    for (i, (_, s)) in sers.iter().enumerate() {
        for t in s.elements().filter(|e| local(e) == "trendline") {
            let get = |k: &str| child(t, k).and_then(|v| v.attr("val"));
            ch.trends.push(Trend { series: i as u32, kind: get("trendlineType").unwrap_or("linear").into(), order: get("order").or(get("period")).and_then(|v| v.parse().ok()).unwrap_or(2), equation: told(t, "dispEq"), r2: told(t, "dispRSqr"), ahead: number(child(t, "forward")).unwrap_or(0.0) });
        }
    }
    let lines: Vec<&(&Xml, &Xml)> = sers.iter().enumerate().filter(|(i, _)| kind_at(*i) == ChartKind::Line).map(|x| x.1).collect();
    ch.markers = lines.iter().any(|(g, s)| match follow(s, "marker/symbol").and_then(|m| m.attr("val")) { Some(m) => m != "none", None => told(g, "marker") });
    ch.smooth = lines.iter().any(|(_, s)| told(s, "smooth"));
    ch.gap = groups.iter().filter(|g| local(g) == "barChart").find_map(|g| number(child(g, "gapWidth"))).map(|n| n as u32).filter(|n| *n != 80);
    for (n, at) in axis_places(plot, ch.kind).into_iter().enumerate() {
        let Some(a) = at.map(|i| groups[i]) else { continue };
        let scale = |k: &str| number(follow(a, "scaling").and_then(|s| child(s, k)));
        let usual = n == 1;
        let one = Axis {
            min: scale("min"), max: scale("max"), step: number(child(a, "majorUnit")), log: scale("logBase").is_some(), back: follow(a, "scaling/orientation").and_then(|o| o.attr("val")) == Some("maxMin"), hide: told(a, "delete"),
            num: child(a, "numFmt").filter(|n| !on(n.attr("sourceLinked"))).and_then(|n| n.attr("formatCode")).filter(|c| *c != "General").map(String::from),
            grid: Some(child(a, "majorGridlines").is_some()).filter(|g| *g != usual), fine: child(a, "minorGridlines").is_some(),
        };
        *[&mut ch.x_axis, &mut ch.y_axis, &mut ch.y2_axis][n] = one;
    }
    ch.back = child(x, "spPr").and_then(|s| fill_of(Some(s), theme)).filter(|c| c != "FFFFFF");
}

// ---- Writing ----

/// Gives a file that declares the format under another prefix the usual ones.
fn usual_names(x: &mut Xml) {
    fn go(x: &mut Xml, top: bool) {
        if !top && x.attr("xmlns").is_some() { return; }
        if !x.name.contains(':') { x.name = format!("c:{}", x.name); }
        for e in x.elements_mut() { go(e, false); }
    }
    if !x.name.contains(':') { go(x, true); x.unset("xmlns"); x.set("xmlns:c", CHART); }
    if x.attr("xmlns:a").is_none() { x.set("xmlns:a", MAIN); }
}
/// The places Excel allows for labels. It refuses a file with any other.
fn label_places(kind: ChartKind, stacked: bool) -> &'static [&'static str] {
    match kind {
        ChartKind::Column | ChartKind::Bar => if stacked { &["ctr", "inEnd", "inBase"] } else { &["ctr", "inEnd", "inBase", "outEnd"] },
        ChartKind::Line | ChartKind::Scatter => &["t", "b", "l", "r", "ctr"], ChartKind::Pie => &["ctr", "inEnd", "outEnd", "bestFit"], _ => &[],
    }
}
/// Changes in a chart's XML what differs between the two.
pub(crate) fn change(mut x: Xml, was: &Chart, now: &Chart, wb: &Workbook, sheet: usize) -> Xml {
    usual_names(&mut x);
    let mut was = was.clone();
    if (was.kind, was.stacked, was.percent, &was.parts, was.data) != (now.kind, now.stacked, now.percent, &now.parts, now.data) {
        let Ok(new) = Xml::parse(write_plain(wb, sheet, now).as_bytes()) else { return x };
        rebuild(&mut x, new, &was, now);
        match read(&x, wb, sheet) { Some(w) => was = w, None => { let Ok(new) = Xml::parse(write_plain(wb, sheet, now).as_bytes()) else { return x }; x = new; was = read(&x, wb, sheet).unwrap_or_default(); } }
    }
    let combo = now.kind == ChartKind::Combo;
    let kind_at = |i: usize| now.part(i).map_or(now.kind, |p| p.kind);
    let stacked_at = |i: usize| now.part(i).map_or(now.stacked, |p| p.stacked);
    if was.title != now.title { if let Some(c) = child_mut(&mut x, "chart") { retitle(c, INNER, &now.title, 1400); put(c, INNER, yes("c:autoTitleDeleted", now.title.is_empty())); } }
    legend(&mut x, &was, now, wb, sheet);
    let places = follow(&x, "chart/plotArea").map(|p| axis_places(p, now.kind)).unwrap_or_default();
    if let Some(plot) = plot_mut(&mut x) {
        let all = [(&was.x_axis, &now.x_axis, &was.x_title, &now.x_title), (&was.y_axis, &now.y_axis, &was.y_title, &now.y_title), (&was.y2_axis, &now.y2_axis, &was.y2_title, &now.y2_title)];
        for (n, (old, new, t0, t1)) in all.into_iter().enumerate() {
            let Some(a) = places[n].and_then(|i| plot.elements_mut().nth(i)) else { continue };
            if t0 != t1 { retitle(a, AXIS, t1, 1000); }
            if old != new { write_axis(a, old, new, n == 1); }
        }
        if was.gap != now.gap { for g in plot.elements_mut().filter(|g| local(g) == "barChart") { put(g, GROUP, val("c:gapWidth", &now.gap.unwrap_or(80).min(500).to_string())); } }
    }
    if was.colors != now.colors {
        let color = |c: &Chart, i: usize| c.colors.get(&(i as u32)).cloned().unwrap_or_else(|| PALETTE[i % PALETTE.len()].into());
        each_series(&mut x, combo, &mut |i, s| {
            if !is_round(now.kind) { if color(&was, i) != color(now, i) { paint_ser(s, kind_at(i), &color(now, i)); for t in s.elements_mut().filter(|e| local(e) == "trendline") { if let Some(l) = child_mut(t, "spPr").and_then(|p| child_mut(p, "ln")) { paint(l, LINE, &color(now, i)); } } } return; }
            let ends: BTreeSet<u32> = was.colors.keys().chain(now.colors.keys()).copied().collect();
            for k in ends.into_iter().filter(|k| i == 0 && color(&was, *k as usize) != color(now, *k as usize)) {
                let mine = |d: &Xml| local(d) == "dPt" && child(d, "idx").and_then(|v| v.attr("val")) == Some(&k.to_string());
                if !s.elements().any(mine) {
                    let e = Xml::new("c:dPt").child(val("c:idx", &k.to_string())).child(yes("c:bubble3D", false)).child(Xml::new("c:spPr"));
                    let later = s.children.iter().position(|c| matches!(c, Node::Element(d) if local(d) == "dPt" && number(child(d, "idx")).is_some_and(|n| n > f64::from(k))));
                    match later { Some(at) => s.children.insert(at, Node::Element(e)), None => insert(s, SER, e) }
                }
                let d = s.elements_mut().find(|d| mine(d)).unwrap();
                paint(have(d, &["idx", "invertIfNegative", "marker", "bubble3D", "explosion", "spPr", "pictureOptions", "extLst"], "c:spPr"), SHAPE, &color(now, k as usize));
            }
        });
    }
    if (was.labels, &was.labelled, &was.label) != (now.labels, &now.labelled, &now.label) {
        if let Some(plot) = plot_mut(&mut x) { for g in plot.elements_mut().filter(|g| local(g).ends_with("Chart")) { drop(g, &["dLbls"]); } }
        each_series(&mut x, combo, &mut |i, s| {
            if !now.labels || !now.labelled.is_empty() && !now.labelled.contains(&(i as u32)) { drop(s, &["dLbls"]); return; }
            write_labels(s, &now.label, kind_at(i), stacked_at(i));
        });
    }
    if was.trends != now.trends {
        each_series(&mut x, combo, &mut |i, s| {
            let of = |c: &Chart| c.trends.iter().filter(|t| t.series as usize == i).cloned().collect::<Vec<_>>();
            let (old, new) = (of(&was), of(now));
            if old == new { return; }
            let mut kept: Vec<Xml> = s.elements().filter(|e| local(e) == "trendline").cloned().collect();
            drop(s, &["trendline"]);
            if is_round(kind_at(i)) || stacked_at(i) { return; }
            let color = now.colors.get(&(i as u32)).cloned().unwrap_or_else(|| PALETTE[i % PALETTE.len()].into());
            let at = s.children.iter().position(|c| matches!(c, Node::Element(e) if ["errBars", "cat", "xVal", "val", "yVal", "bubbleSize", "smooth", "shape", "extLst"].contains(&local(e)))).unwrap_or(s.children.len());
            for (k, t) in new.iter().enumerate() {
                let mut e = if k < kept.len() { std::mem::take(&mut kept[k]) } else { Xml::new("c:trendline").child(Xml::new("c:spPr").child(Xml::new("a:ln").with("w", "19050").with("cap", "rnd").child(solid(&color)).child(val("a:prstDash", "sysDot")))) };
                write_trend(&mut e, t);
                s.children.insert(at + k, Node::Element(e));
            }
        });
    }
    if (was.markers, was.smooth) != (now.markers, now.smooth) {
        each_series(&mut x, combo, &mut |i, s| {
            if kind_at(i) != ChartKind::Line { return; }
            if was.smooth != now.smooth { put(s, SER, yes("c:smooth", now.smooth)); }
            if was.markers == now.markers { return; }
            if !now.markers { put(s, SER, Xml::new("c:marker").child(val("c:symbol", "none"))); return; }
            let c = now.colors.get(&(i as u32)).cloned().unwrap_or_else(|| PALETTE[i % PALETTE.len()].into());
            put(s, SER, Xml::new("c:marker").child(val("c:symbol", "circle")).child(val("c:size", "5")).child(Xml::new("c:spPr").child(solid(&c)).child(Xml::new("a:ln").with("w", "9525").child(solid(&c)))));
        });
        if now.markers { if let Some(plot) = plot_mut(&mut x) { for g in plot.elements_mut().filter(|g| local(g) == "lineChart") { put(g, GROUP, yes("c:marker", true)); } } }
    }
    if was.back != now.back { background(&mut x, was.back.as_deref(), now.back.as_deref()); }
    x
}
/// Another kind, other cells or another stacking: the groups are made anew, with what still fits of the old ones.
fn rebuild(x: &mut Xml, new: Xml, was: &Chart, now: &Chart) {
    let Some(plot) = plot_mut(x) else { return };
    let old: Vec<(ChartKind, Xml)> = { let g: Vec<&Xml> = plot.elements().collect(); series_places(plot, was.kind == ChartKind::Combo).into_iter().enumerate().filter_map(|(i, (a, b))| Some((was.part(i).map_or(was.kind, |p| p.kind), g[a].elements().nth(b)?.clone()))).collect() };
    let bars = plot.elements().find(|g| local(g) == "barChart").cloned();
    let Some(mut made) = follow(&new, "chart/plotArea").cloned() else { return };
    let family = |k: ChartKind| match k { ChartKind::Bar => ChartKind::Column, ChartKind::Doughnut => ChartKind::Pie, k => k };
    let at = series_places(&made, now.kind == ChartKind::Combo);
    for (i, (g, s)) in at.into_iter().enumerate() {
        let kind = now.part(i).map_or(now.kind, |p| p.kind);
        let Some((_, mut e)) = old.get(i).filter(|o| family(o.0) == family(kind)).cloned() else { continue };
        let slot = made.elements_mut().nth(g).and_then(|g| g.elements_mut().nth(s)).unwrap();
        for k in ["idx", "order", "tx", "cat", "xVal", "val", "yVal"] { drop(&mut e, &[k]); if let Some(n) = child(slot, k) { insert(&mut e, SER, n.clone()); } }
        let stacked = now.part(i).map_or(now.stacked, |p| p.stacked);
        if stacked { drop(&mut e, &["trendline"]); }
        let fine = label_places(kind, stacked);
        each_mut(&mut e, &mut |l| if matches!(local(l), "dLbls" | "dLbl") && child(l, "dLblPos").is_some_and(|p| !fine.contains(&p.attr("val").unwrap_or(""))) { drop(l, &["dLblPos"]); });
        *slot = e;
    }
    if let Some(b) = bars { for g in made.elements_mut().filter(|g| local(g) == "barChart") { if let Some(w) = child(&b, "gapWidth") { put(g, GROUP, w.clone()); } if now.kind != ChartKind::Combo && was.stacked == now.stacked { if let Some(w) = child(&b, "overlap") { put(g, GROUP, w.clone()); } } } }
    // The axes stay when the same ones are needed, and otherwise give their looks to the new ones.
    let is_axis = |e: &Xml| local(e).ends_with("Ax");
    let (a0, a1) = (axis_places(plot, was.kind), axis_places(&made, now.kind));
    let of = |p: &Xml, l: [Option<usize>; 3]| l.map(|i| i.and_then(|i| p.elements().nth(i)).cloned());
    let (had, mut want) = (of(plot, a0), of(&made, a1));
    for (o, w) in had.iter().zip(want.iter_mut()) {
        let (Some(o), Some(w)) = (o, w) else { continue };
        for k in ["majorGridlines", "minorGridlines", "title", "numFmt", "majorTickMark", "minorTickMark", "tickLblPos", "spPr", "txPr"] { drop(w, &[k]); if let Some(e) = child(o, k) { insert(w, AXIS, e.clone()); } }
        if local(o) == local(w) || local(o) != "catAx" && local(w) != "catAx" && local(o) != "dateAx" { if let Some(s) = child(o, "scaling") { put(w, AXIS, s.clone()); } if local(w) == "valAx" { if let Some(s) = child(o, "majorUnit") { insert(w, AXIS, s.clone()); } } }
        if let Some(d) = child(o, "delete") { put(w, AXIS, d.clone()); }
        // A sideways chart turns the axes, and their titles with them.
        if local(w) == "valAx" || local(w) == "catAx" { if let Some(b) = child_mut(w, "title").and_then(|t| child_mut(t, "tx")).and_then(|t| child_mut(t, "rich")).and_then(|t| child_mut(t, "bodyPr")) { b.unset("rot"); b.unset("vert"); } }
    }
    for (i, w) in a1.into_iter().zip(want) { if let (Some(i), Some(w)) = (i, w) { if let Some(e) = made.elements_mut().nth(i) { *e = w; } } }
    let first = plot.children.iter().position(|c| matches!(c, Node::Element(e) if local(e).ends_with("Chart"))).unwrap_or(0);
    plot.children.retain(|c| !matches!(c, Node::Element(e) if local(e).ends_with("Chart") || is_axis(e)));
    let new: Vec<Node> = made.children.into_iter().filter(|c| matches!(c, Node::Element(e) if local(e).ends_with("Chart") || is_axis(e))).collect();
    plot.children.splice(first..first, new);
}
/// Changes the words of a title and keeps its looks.
fn retitle(x: &mut Xml, order: &[&str], text: &str, size: u32) {
    if text.is_empty() { drop(x, &["title"]); return; }
    let size = size.to_string();
    let run = |looks: Option<Xml>| Xml::new("a:r").child(looks.unwrap_or_else(|| Xml::new("a:rPr").with("lang", "en-US").with("sz", &size).with("b", "0"))).child(Xml::new("a:t").text(text));
    if child(x, "title").is_none() { insert(x, order, Xml::new("c:title").child(yes("c:overlay", false))); }
    let t = child_mut(x, "title").unwrap();
    if let Some(r) = child_mut(t, "tx").and_then(|t| child_mut(t, "rich")) {
        let looks = deep(r, "r").and_then(|r| child(r, "rPr")).cloned();
        let mut p = deep(r, "p").cloned().unwrap_or_else(|| Xml::new("a:p"));
        drop(&mut p, &["r", "br", "fld", "endParaRPr"]);
        p.push(run(looks));
        drop(r, &["p"]);
        r.push(p);
        return;
    }
    // A title that Excel worked out itself has its looks beside it.
    let looks = child(t, "txPr").cloned();
    let mut r = Xml::new("c:rich").child(looks.as_ref().and_then(|l| child(l, "bodyPr")).cloned().unwrap_or_else(|| Xml::new("a:bodyPr")));
    let mut p = Xml::new("a:p");
    p.push(looks.as_ref().and_then(|l| deep(l, "pPr")).cloned().unwrap_or_else(|| Xml::new("a:pPr").child(Xml::new("a:defRPr").with("sz", &size).with("b", "0"))));
    p.push(run(looks.as_ref().map(|_| Xml::new("a:rPr").with("lang", "en-US"))));
    r.push(p);
    put(t, TITLE, Xml::new("c:tx").child(r));
}
fn legend(x: &mut Xml, was: &Chart, now: &Chart, wb: &Workbook, sheet: usize) {
    let many = wb.chart_data(sheet, now).series.len() > 1;
    let place = |c: &Chart| match c.legend.as_str() { "" => if is_round(now.kind) { "right" } else if many { "bottom" } else { "none" }, l => l }.to_string();
    let (old, new) = (place(was), place(now));
    let Some(c) = child_mut(x, "chart") else { return };
    if old == new && child(c, "legend").is_some() == (new != "none") { return; }
    if new == "none" { drop(c, &["legend"]); return; }
    let l = have(c, INNER, "c:legend");
    drop(l, &["layout"]);
    let order = &["legendPos", "legendEntry", "layout", "overlay", "spPr", "txPr", "extLst"];
    put(l, order, val("c:legendPos", match new.as_str() { "left" => "l", "top" => "t", "bottom" => "b", _ => "r" }));
    if child(l, "overlay").is_none() { insert(l, order, yes("c:overlay", false)); }
}
fn write_axis(a: &mut Xml, old: &Axis, new: &Axis, grid: bool) {
    let values = local(a) == "valAx";
    let s = have(a, AXIS, "c:scaling");
    for (k, o, n) in [("c:max", old.max, new.max), ("c:min", old.min, new.min)] { if o != n && values { drop(s, &[&k[2..]]); if let Some(v) = n { insert(s, SCALE, val(k, &v.to_string())); } } }
    if old.log != new.log && values { drop(s, &["logBase"]); if new.log { insert(s, SCALE, val("c:logBase", "10")); } }
    if old.back != new.back { put(s, SCALE, val("c:orientation", if new.back { "maxMin" } else { "minMax" })); }
    if old.hide != new.hide { put(a, AXIS, yes("c:delete", new.hide)); }
    if old.step != new.step && values { drop(a, &["majorUnit"]); if let Some(v) = new.step.filter(|v| *v > 0.0) { insert(a, AXIS, val("c:majorUnit", &v.to_string())); } }
    if old.num != new.num { put(a, AXIS, Xml::new("c:numFmt").with("formatCode", new.num.as_deref().unwrap_or("General")).with("sourceLinked", if new.num.is_some() { "0" } else { "1" })); }
    let line = |name: &str, c: &str| Xml::new(name).child(Xml::new("c:spPr").child(Xml::new("a:ln").with("w", "9525").child(solid(c))));
    if old.grid != new.grid { drop(a, &["majorGridlines"]); if new.grid.unwrap_or(grid) { insert(a, AXIS, line("c:majorGridlines", "E3E3E3")); } }
    if old.fine != new.fine { drop(a, &["minorGridlines"]); if new.fine { insert(a, AXIS, line("c:minorGridlines", "F2F2F2")); } }
}
fn write_labels(s: &mut Xml, l: &Labels, kind: ChartKind, stacked: bool) {
    let round = is_round(kind);
    let fresh = child(s, "dLbls").is_none();
    let e = have(s, SER, "c:dLbls");
    drop(e, &["delete"]);
    let usual = !(l.value || l.percent || l.name || l.series);
    if fresh && round {
        // Shares stand in white inside the slices.
        put(e, DLBLS, Xml::new("c:spPr").child(Xml::new("a:noFill")));
        put(e, DLBLS, Xml::new("c:txPr").child(Xml::new("a:bodyPr")).child(Xml::new("a:lstStyle")).child(Xml::new("a:p").child(Xml::new("a:pPr").child(Xml::new("a:defRPr").with("sz", "900").with("b", "1").child(solid("FFFFFF")))).child(Xml::new("a:endParaRPr").with("lang", "en-US"))));
    }
    match &l.num { Some(c) => put(e, DLBLS, Xml::new("c:numFmt").with("formatCode", c).with("sourceLinked", "0")), None if round && (usual || l.percent) => put(e, DLBLS, Xml::new("c:numFmt").with("formatCode", "0%").with("sourceLinked", "0")), None => drop(e, &["numFmt"]) }
    for (k, v) in [("c:showLegendKey", false), ("c:showVal", l.value || usual && !round), ("c:showCatName", l.name), ("c:showSerName", l.series), ("c:showPercent", round && (l.percent || usual)), ("c:showBubbleSize", false)] { put(e, DLBLS, yes(k, v)); }
    drop(e, &["dLblPos", "dLbl"]);
    if label_places(kind, stacked).contains(&l.place.as_str()) { insert(e, DLBLS, val("c:dLblPos", &l.place)); }
}
fn write_trend(e: &mut Xml, t: &Trend) {
    drop(e, &["order", "period", "forward"]);
    put(e, TREND, val("c:trendlineType", &t.kind));
    if t.kind == "poly" { insert(e, TREND, val("c:order", &t.order.clamp(2, 6).to_string())); }
    if t.kind == "movingAvg" { insert(e, TREND, val("c:period", &t.order.max(2).to_string())); }
    let plain = t.kind != "movingAvg";
    if plain && t.ahead > 0.0 { insert(e, TREND, val("c:forward", &t.ahead.to_string())); }
    put(e, TREND, yes("c:dispRSqr", t.r2 && plain));
    put(e, TREND, yes("c:dispEq", t.equation && plain));
    if !plain || !(t.r2 || t.equation) { drop(e, &["trendlineLbl"]); }
}
pub(crate) fn is_dark(c: &str) -> bool { let n = |i: usize| f64::from(u8::from_str_radix(c.get(i..i + 2).unwrap_or("FF"), 16).unwrap_or(255)); n(0) * 0.299 + n(2) * 0.587 + n(4) * 0.114 < 128.0 }
fn background(x: &mut Xml, was: Option<&str>, now: Option<&str>) {
    paint(have(x, SPACE, "c:spPr"), SHAPE, now.unwrap_or("FFFFFF"));
    let dark = |c: Option<&str>| c.is_some_and(is_dark);
    if dark(was) == dark(now) { return; }
    let ink = if dark(now) { "F2F2F2" } else { "595959" };
    // Words without a colour of their own take it from the chart.
    let t = have(x, SPACE, "c:txPr");
    if deep(t, "defRPr").is_none() { *t = Xml::new("c:txPr").child(Xml::new("a:bodyPr")).child(Xml::new("a:lstStyle")).child(Xml::new("a:p").child(Xml::new("a:pPr").child(Xml::new("a:defRPr"))).child(Xml::new("a:endParaRPr").with("lang", "en-US"))); }
    let order = &["ln", "noFill", "solidFill", "gradFill", "blipFill", "pattFill", "grpFill", "effectLst", "highlight", "latin", "ea", "cs", "sym"];
    fn words(e: &mut Xml, ink: &str, order: &[&str]) {
        // Labels in the marks keep their own.
        if local(e) == "dLbls" && deep(e, "srgbClr").is_some_and(|c| c.attr("val") == Some("FFFFFF")) { return; }
        if matches!(local(e), "defRPr" | "rPr") { paint(e, order, ink); }
        for c in e.elements_mut() { words(c, ink, order); }
    }
    words(x, ink, order);
}
