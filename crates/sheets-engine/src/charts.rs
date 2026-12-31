//! Charts: reading those Gridwell can draw, and writing its own.
use crate::carry::{child, deep, follow, local};
use crate::formula;
use crate::structure::{Chart, ChartKind, Part};
use crate::workbook::{Rect, Sheet, Workbook};
use crate::xlsx::{read_range, write_range};
use ooxml::Xml;

fn val<'a>(x: &'a Xml, path: &str) -> Option<&'a str> { follow(x, path)?.attr("val") }
/// Reads a chart that Gridwell can draw, without its place. Others give None and stay in the file untouched.
pub(crate) fn read(x: &Xml, wb: &Workbook, sheet: usize) -> Option<Chart> {
    let s: &Sheet = &wb.sheets[sheet];
    let inner = child(x, "chart")?;
    let plot = child(inner, "plotArea")?;
    let groups: Vec<&Xml> = plot.elements().filter(|e| local(e).ends_with("Chart")).collect();
    let kind_of = |group: &Xml| Some(match local(group) {
        "barChart" => if val(group, "barDir") == Some("bar") { ChartKind::Bar } else { ChartKind::Column },
        "lineChart" => ChartKind::Line, "areaChart" => ChartKind::Area, "pieChart" => ChartKind::Pie, "doughnutChart" => ChartKind::Doughnut, "scatterChart" => ChartKind::Scatter, _ => return None,
    });
    let combo = groups.len() > 1;
    let kind = if combo { ChartKind::Combo } else { kind_of(groups.first()?)? };
    let grouping = val(groups[0], "grouping");
    let ids = |g: &Xml| g.elements().filter(|e| local(e) == "axId").filter_map(|e| e.attr("val").map(String::from)).collect::<Vec<_>>();
    let pairs = crate::chartlook::pairs(plot);
    if pairs.len() > 2 { return None; }
    let here = |x: &Xml| read_range(&deep(x, "f")?.content()).filter(|(n, _)| n.as_ref().is_none_or(|n| n.eq_ignore_ascii_case(&s.name))).map(|x| x.1);
    let mut all: Option<Rect> = None;
    let mut add = |a: Rect| all = Some(all.map_or(a, |b| Rect { r0: a.r0.min(b.r0), c0: a.c0.min(b.c0), r1: a.r1.max(b.r1), c1: a.c1.max(b.c1) }));
    let mut found: Vec<(u32, Rect, Part)> = Vec::new();

    for group in &groups {
        let part = Part { kind: kind_of(group)?, stacked: val(group, "grouping") == Some("stacked"), second: ids(group) != pairs[0] };
        if combo && (!matches!(part.kind, ChartKind::Column | ChartKind::Line | ChartKind::Area) || val(group, "grouping") == Some("percentStacked")) { return None; }

        for one in group.elements().filter(|e| local(e) == "ser") {
            let v = here(child(one, if kind == ChartKind::Scatter { "yVal" } else { "val" })?)?;
            add(v);
            found.push((val(one, "order").and_then(|o| o.parse().ok()).unwrap_or(0), v, part));
            for k in ["tx", "cat", "xVal"] { if let Some(x) = child(one, k).filter(|x| deep(x, "f").is_some()) { add(here(x)?); } }

        }
    }
    if combo { found.sort_by_key(|x| x.0); }
    let values: Vec<Rect> = found.iter().map(|x| x.1).collect();
    let title = |x: Option<&Xml>| x.and_then(|x| follow(x, "title/tx/rich")).map(texts).unwrap_or_default();
    let [x_title, y_title, y2_title] = crate::chartlook::axis_places(plot, kind).map(|i| title(i.and_then(|i| plot.elements().nth(i))));
    let legend = match child(inner, "legend") { None => "none", Some(l) => match val(l, "legendPos") { Some("l") => "left", Some("t") => "top", Some("b") => "bottom", _ => "right" } };
    // The legend that Gridwell would choose itself counts as not set.
    let usual = if matches!(kind, ChartKind::Pie | ChartKind::Doughnut) { "right" } else if values.len() > 1 { "bottom" } else { "none" };
    let mut chart = Chart { kind, title: title(Some(inner)), stacked: !combo && matches!(grouping, Some("stacked" | "percentStacked")), percent: !combo && grouping == Some("percentStacked"), parts: if combo { found.iter().map(|x| x.2).collect() } else { vec![] }, y2_title, x_title, y_title, legend: if legend == usual { "" } else { legend }.into(), data: all?, numbered: kind == ChartKind::Scatter && groups[0].elements().any(|e| local(e) == "ser" && child(e, "xVal").is_none()), ..Chart::default() };
    // Only accept it if Gridwell would read the same cells as the same series.
    if chart.data.check_size().is_err() || !references(wb, s, &chart).iter().map(|r| r.values).eq(values.iter().copied()) { return None; }
    crate::chartlook::read_look(x, wb, &mut chart, values.len(), values.first().map_or(0, |v| (v.rows() * v.cols()) as usize));
    Some(chart)
}
fn texts(x: &Xml) -> String { if local(x) == "t" { x.content() } else { x.elements().map(texts).collect() } }

struct SeriesRef { name: Option<Rect>, labels: Option<Rect>, values: Rect }
fn references(wb: &Workbook, s: &Sheet, ch: &Chart) -> Vec<SeriesRef> {
    let (l, d) = (wb.layout(s, ch), ch.data);
    let line = |j: u32, i0: u32, i1: u32| if l.by_row { Rect { r0: d.r0 + j, r1: d.r0 + j, c0: d.c0 + i0, c1: d.c0 + i1 } } else { Rect { r0: d.r0 + i0, r1: d.r0 + i1, c0: d.c0 + j, c1: d.c0 + j } };
    let (len, count) = if l.by_row { (d.cols(), d.rows()) } else { (d.rows(), d.cols()) };
    let (i0, j0) = (u32::from(l.names), u32::from(l.labels));
    let count = if matches!(ch.kind, ChartKind::Pie | ChartKind::Doughnut) { count.min(j0 + 1) } else { count };
    (j0..count).map(|j| SeriesRef {
        name: l.names.then(|| line(j, 0, 0)), labels: l.labels.then(|| line(0, i0, len - 1)), values: line(j, i0, len - 1),
    }).collect()
}

pub(crate) const PALETTE: [&str; 8] = ["A3205F", "2E75B6", "E08A1E", "3A8F5C", "7A5BB5", "C8463C", "3B9AA8", "8A8A8A"];
pub(crate) fn write(wb: &Workbook, sheet: usize, ch: &Chart) -> Vec<u8> {
    let plain = write_plain(wb, sheet, ch);
    let Ok(x) = Xml::parse(plain.as_bytes()) else { return plain.into_bytes() };
    match read(&x, wb, sheet) { Some(was) => crate::chartlook::change(x, &was, ch, wb, sheet).to_bytes(), None => plain.into_bytes() }
}
/// A chart in Gridwell's own look, without its options.
pub(crate) fn write_plain(wb: &Workbook, sheet: usize, ch: &Chart) -> String {
    let s = &wb.sheets[sheet];
    let esc = |t: &str| String::from_utf8(Xml::new("a").text(t).to_bytes()).unwrap_or_default().split_once("<a>").map_or(String::new(), |x| x.1.trim_end_matches("</a>").to_string());
    let q = formula::quote_sheet(&s.name);
    let address = |a: Rect| esc(&format!("{q}!{}", write_range(a, "$")));
    let strings = |a: Rect| { let v: Vec<String> = a.keys(sheet).map(|k| wb.display(k)).collect(); format!("<c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val=\"{}\"/>{}</c:strCache></c:strRef>", address(a), v.len(), v.iter().enumerate().map(|(i, t)| format!("<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>", esc(t))).collect::<String>()) };
    let numbers = |a: Rect| format!("<c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val=\"{}\"/>{}</c:numCache></c:numRef>", address(a), a.rows() * a.cols(), a.keys(sheet).enumerate().filter_map(|(i, k)| match wb.value(k) { crate::value::Value::Num(n) => Some(format!("<c:pt idx=\"{i}\"><c:v>{n}</c:v></c:pt>")), _ => None }).collect::<String>());
    let title = |t: &str, size: u32| if t.is_empty() { String::new() } else { format!("<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz=\"{size}\" b=\"0\"/></a:pPr><a:r><a:rPr lang=\"en-US\" sz=\"{size}\" b=\"0\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val=\"0\"/></c:title>", esc(t)) };
    let fill = |c: &str| format!("<a:solidFill><a:srgbClr val=\"{c}\"/></a:solidFill>");
    let round = matches!(ch.kind, ChartKind::Pie | ChartKind::Doughnut);
    let refs = references(wb, s, ch);
    let series_of = |i: usize, kind: ChartKind| -> String {
        let r = &refs[i];
        let c = PALETTE[i % PALETTE.len()];
        let mut x = format!("<c:ser><c:idx val=\"{i}\"/><c:order val=\"{i}\"/>");
        if let Some(n) = r.name { x += &format!("<c:tx>{}</c:tx>", strings(n)); }
        match kind {
            ChartKind::Line => x += &format!("<c:spPr><a:ln w=\"28575\" cap=\"rnd\">{}<a:round/></a:ln></c:spPr><c:marker><c:symbol val=\"none\"/></c:marker>", fill(c)),
            ChartKind::Scatter => x += &format!("<c:spPr><a:ln w=\"19050\"><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val=\"circle\"/><c:size val=\"6\"/><c:spPr>{}</c:spPr></c:marker>", fill(c)),
            _ if round => for k in 0..(r.values.rows() * r.values.cols()).min(200) { x += &format!("<c:dPt><c:idx val=\"{k}\"/><c:bubble3D val=\"0\"/><c:spPr>{}</c:spPr></c:dPt>", fill(PALETTE[k as usize % PALETTE.len()])); },
            _ => x += &format!("<c:spPr>{}</c:spPr>{}", fill(c), if matches!(kind, ChartKind::Area) { "" } else { "<c:invertIfNegative val=\"0\"/>" }),
        }

        if kind == ChartKind::Scatter {
            if let Some(l) = r.labels { x += &format!("<c:xVal>{}</c:xVal>", numbers(l)); }
            x += &format!("<c:yVal>{}</c:yVal><c:smooth val=\"0\"/>", numbers(r.values));
        } else {
            if let Some(l) = r.labels { x += &format!("<c:cat>{}</c:cat>", strings(l)); }
            x += &format!("<c:val>{}</c:val>", numbers(r.values));
            if kind == ChartKind::Line { x += "<c:smooth val=\"0\"/>"; }
        }
        x + "</c:ser>"
    };
    // The groups of a combined chart, in the order they are painted: areas, columns, lines, and the second axis after the first.
    let whole = Part { kind: ch.kind, stacked: ch.stacked, second: false };
    let mut groups: Vec<(Part, Vec<usize>)> = Vec::new();
    for i in 0..refs.len() {
        let p = ch.part(i).unwrap_or(whole);
        match groups.iter_mut().find(|g| (g.0.kind, g.0.second) == (p.kind, p.second)) { Some(g) => g.1.push(i), None => groups.push((p, vec![i])) }
    }
    if groups.is_empty() { groups.push((whole, vec![])); }
    groups.sort_by_key(|g| (g.0.second, match g.0.kind { ChartKind::Area => 0, ChartKind::Line => 2, _ => 1 }));
    let plot: String = groups.iter().map(|(p, l)| {
        let series: String = l.iter().map(|i| series_of(*i, p.kind)).collect();
        let axes = if p.second { "<c:axId val=\"333333333\"/><c:axId val=\"444444444\"/>" } else { "<c:axId val=\"111111111\"/><c:axId val=\"222222222\"/>" };
        let group = if ch.percent { "percentStacked" } else if p.stacked { "stacked" } else { "standard" };
        match p.kind {
            ChartKind::Column | ChartKind::Bar => format!("<c:barChart><c:barDir val=\"{}\"/><c:grouping val=\"{}\"/><c:varyColors val=\"0\"/>{series}<c:gapWidth val=\"80\"/>{}{axes}</c:barChart>", if p.kind == ChartKind::Bar { "bar" } else { "col" }, if p.stacked { group } else { "clustered" }, if p.stacked { "<c:overlap val=\"100\"/>" } else { "" }),
            ChartKind::Line => format!("<c:lineChart><c:grouping val=\"{group}\"/><c:varyColors val=\"0\"/>{series}<c:marker val=\"1\"/>{axes}</c:lineChart>"),
            ChartKind::Area => format!("<c:areaChart><c:grouping val=\"{group}\"/><c:varyColors val=\"0\"/>{series}{axes}</c:areaChart>"),
            ChartKind::Pie => format!("<c:pieChart><c:varyColors val=\"1\"/>{series}<c:firstSliceAng val=\"0\"/></c:pieChart>"),
            ChartKind::Doughnut => format!("<c:doughnutChart><c:varyColors val=\"1\"/>{series}<c:firstSliceAng val=\"0\"/><c:holeSize val=\"58\"/></c:doughnutChart>"),
            ChartKind::Scatter => format!("<c:scatterChart><c:scatterStyle val=\"lineMarker\"/><c:varyColors val=\"0\"/>{series}{axes}</c:scatterChart>"),
            ChartKind::Combo => String::new(),
        }
    }).collect();
    let grid = "<c:majorGridlines><c:spPr><a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"E3E3E3\"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>";
    let flat = ch.kind == ChartKind::Bar;
    let axis = |tag: &str, id: &str, cross: &str, pos: &str, t: &str, grid: &str, end: &str| format!("<c:{tag}><c:axId val=\"{id}\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{pos}\"/>{grid}{}<c:numFmt formatCode=\"{}\" sourceLinked=\"1\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/><c:crossAx val=\"{cross}\"/><c:crosses val=\"autoZero\"/>{end}</c:{tag}>", title(t, 1000), if ch.percent && tag == "valAx" { "0%" } else { "General" });
    let (one, two) = ("111111111", "222222222");
    let lines = if round { String::new() } else {
        let first = if ch.kind == ChartKind::Scatter { axis("valAx", one, two, "b", &ch.x_title, "", "<c:crossBetween val=\"midCat\"/>") } else { axis("catAx", one, two, if flat { "l" } else { "b" }, &ch.x_title, "", "<c:auto val=\"1\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"0\"/>") };
        let mut l = first + &axis("valAx", two, one, if flat { "b" } else { "l" }, &ch.y_title, grid, if ch.kind == ChartKind::Scatter { "<c:crossBetween val=\"midCat\"/>" } else { "<c:crossBetween val=\"between\"/>" });
        if groups.iter().any(|g| g.0.second) {
            l += &axis("valAx", "444444444", "333333333", "r", &ch.y2_title, "", "<c:crossBetween val=\"between\"/>").replace("<c:crosses val=\"autoZero\"/>", "<c:crosses val=\"max\"/>");
            l += &axis("catAx", "333333333", "444444444", "b", "", "", "<c:auto val=\"1\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"0\"/>").replace("<c:delete val=\"0\"/>", "<c:delete val=\"1\"/>");
        }
        l
    };
    let legend = match ch.legend.as_str() { "none" => "", "left" => "l", "top" => "t", "bottom" => "b", "right" => "r", _ => if round { "r" } else if refs.len() > 1 { "b" } else { "" } };
    let legend = if legend.is_empty() { String::new() } else { format!("<c:legend><c:legendPos val=\"{legend}\"/><c:overlay val=\"0\"/></c:legend>") };
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><c:roundedCorners val=\"0\"/><c:chart>{}<c:autoTitleDeleted val=\"{}\"/><c:plotArea><c:layout/>{plot}{lines}</c:plotArea>{legend}<c:plotVisOnly val=\"1\"/><c:dispBlanksAs val=\"gap\"/></c:chart></c:chartSpace>", title(&ch.title, 1400), u8::from(ch.title.is_empty()))
}
