//! Sparklines: small charts inside cells, in groups that share one look.
use crate::carry::{child, local};
use crate::extras::Done;
use crate::formula::{self, Fix};
use crate::parts::{areas, on, Ink};
use crate::value::Value;
use crate::workbook::{Rect, Workbook, MAX_COLS, MAX_ROWS};
use ooxml::{Node, Xml};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the file says about a group beyond the fields that Gridwell knows. It never counts as a difference.
#[derive(Clone, Debug, Default)]
pub struct Rest(Option<Xml>);
impl PartialEq for Rest { fn eq(&self, _: &Rest) -> bool { true } }

const INKS: [(&str, &str, &str); 8] = [("series", "x14:colorSeries", "376092"), ("negative", "x14:colorNegative", "D00000"), ("axis", "x14:colorAxis", "000000"), ("markers", "x14:colorMarkers", "D00000"),
    ("first", "x14:colorFirst", "D00000"), ("last", "x14:colorLast", "D00000"), ("high", "x14:colorHigh", "D00000"), ("low", "x14:colorLow", "D00000")];
const FLAGS: [&str; 9] = ["markers", "high", "low", "first", "last", "negative", "displayXAxis", "displayHidden", "rightToLeft"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sparks {
    /// line, column or stacked (win/loss).
    pub kind: String,
    /// How empty cells are drawn: gap, zero or span.
    pub empty: String,
    pub markers: bool, pub high: bool, pub low: bool, pub first: bool, pub last: bool, pub negative: bool,
    pub axis: bool,
    /// Draws what is in hidden rows and columns too.
    pub hidden: bool,
    /// Plots from right to left.
    pub back: bool,
    /// The ends of the vertical axis: individual, group (the same for all) or custom, with `from` and `to`.
    pub min: String, pub max: String, pub from: Option<f64>, pub to: Option<f64>,
    /// In points.
    pub weight: f64,
    pub colors: BTreeMap<String, String>,
    /// The cells drawn in, by (column, row), and the cells each one draws.
    #[serde(skip)] pub cells: BTreeMap<(u32, u32), String>,
    #[serde(skip)] pub dates: Option<String>,
    #[serde(skip)] pub rest: Rest,
}
impl Default for Sparks {
    fn default() -> Sparks {
        Sparks { kind: "line".into(), empty: "gap".into(), markers: false, high: false, low: false, first: false, last: false, negative: false, axis: false, hidden: false, back: false, min: "individual".into(), max: "individual".into(), from: None, to: None, weight: 0.75,
            colors: INKS.iter().map(|i| (i.0.into(), i.2.into())).collect(), cells: BTreeMap::new(), dates: None, rest: Rest(None) }
    }
}
/// One sparkline as it is drawn.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spark { pub group: usize, pub values: Vec<Option<f64>>, pub min: Option<f64>, pub max: Option<f64> }

impl Sparks {
    fn flags(&mut self) -> [&mut bool; 9] { [&mut self.markers, &mut self.high, &mut self.low, &mut self.first, &mut self.last, &mut self.negative, &mut self.axis, &mut self.hidden, &mut self.back] }
    pub(crate) fn fix(&mut self, home: bool, target: &str, how: Fix) {
        for f in self.cells.values_mut().chain(self.dates.as_mut()) { if let Some(n) = formula::fix(f, home, target, how) { *f = n; } }
    }
}

// ---- Files ----

pub(crate) fn read(x: &Xml, ink: &Ink) -> Vec<Sparks> {
    x.elements().filter(|g| local(g) == "sparklineGroup").filter_map(|g| {
        let mut s = Sparks { kind: g.attr("type").unwrap_or("line").into(), empty: g.attr("displayEmptyCellsAs").unwrap_or("zero").into(), ..Sparks::default() };
        for (f, k) in s.flags().into_iter().zip(FLAGS) { *f = on(g.attr(k)); }
        let num = |k: &str| g.attr(k).and_then(|v| v.parse::<f64>().ok());
        (s.min, s.max) = (g.attr("minAxisType").unwrap_or("individual").into(), g.attr("maxAxisType").unwrap_or("individual").into());
        (s.from, s.to, s.weight) = (num("manualMin"), num("manualMax"), num("lineWeight").unwrap_or(0.75));
        for (k, tag, _) in INKS { if let Some(c) = ink.rgb(child(g, &tag[4..])) { s.colors.insert(k.into(), c); } }
        s.dates = child(g, "f").map(Xml::content).filter(|_| on(g.attr("dateAxis")));
        for l in child(g, "sparklines")?.elements() {
            let Some(a) = child(l, "sqref").and_then(|q| areas(&q.content()).first().copied()) else { continue };
            s.cells.insert((a.c0, a.r0), child(l, "f").map(|f| formula::from_file(&f.content())).unwrap_or_default());
        }
        let mut rest = g.clone();
        rest.children.retain(|c| !matches!(c, Node::Element(e) if matches!(local(e), "sparklines" | "f")));
        s.rest = Rest(Some(rest));
        Some(s).filter(|s| !s.cells.is_empty())
    }).collect()
}

pub(crate) fn write(l: &[Sparks], ink: &Ink) -> Option<Xml> {
    let mut out = Xml::new("x14:sparklineGroups").with("xmlns:xm", "http://schemas.microsoft.com/office/excel/2006/main");
    for s in l {
        let mut s = s.clone();
        let mut g = s.rest.0.take().unwrap_or_else(|| Xml::new("x14:sparklineGroup"));
        let mut put = |k: &str, v: Option<String>| match v { Some(v) => g.set(k, &v), None => g.unset(k) };
        put("type", Some(s.kind.clone()).filter(|k| k != "line"));
        put("displayEmptyCellsAs", Some(s.empty.clone()).filter(|k| k != "zero"));
        put("minAxisType", Some(s.min.clone()).filter(|k| k != "individual"));
        put("maxAxisType", Some(s.max.clone()).filter(|k| k != "individual"));
        put("manualMin", s.from.map(|v| v.to_string()).filter(|_| s.min == "custom"));
        put("manualMax", s.to.map(|v| v.to_string()).filter(|_| s.max == "custom"));
        put("lineWeight", Some(s.weight.to_string()).filter(|_| s.weight != 0.75));
        put("dateAxis", s.dates.as_ref().map(|_| "1".into()));
        for (f, k) in s.flags().into_iter().zip(FLAGS) { put(k, f.then(|| "1".into())); }
        let old = std::mem::take(&mut g.children);
        for (k, tag, _) in INKS {
            let was = old.iter().find_map(|c| match c { Node::Element(e) if local(e) == &tag[4..] => Some(e), _ => None });
            let want = s.colors.get(k).cloned();
            // A colour of the theme stays one while it is not changed.
            if let Some(e) = was.filter(|e| ink.rgb(Some(e)) == want) { g.push(e.clone()); } else if let Some(c) = want { g.push(Xml::new(tag).with("rgb", &format!("FF{c}"))); }
        }
        if let Some(d) = &s.dates { g.push(Xml::new("xm:f").text(d)); }
        let mut all = Xml::new("x14:sparklines");
        for (&(c, r), f) in &s.cells {
            let mut x = Xml::new("x14:sparkline");
            if !f.is_empty() && !f.contains("#REF!") { x.push(Xml::new("xm:f").text(&formula::to_file(f))); }
            all.push(x.child(Xml::new("xm:sqref").text(&formula::cell_name(r, c))));
        }
        g.push(all);
        out.push(g);
    }
    Some(out).filter(|o| o.elements().next().is_some())
}

// ---- Drawing ----

impl Workbook {
    /// The cells that a sparkline draws, with their sheet.
    fn spark_area(&self, s: usize, f: &str) -> Option<(usize, Rect)> {
        let of = |t: &str| crate::xlsx::read_range(t).and_then(|(n, a)| Some((n.map_or(Some(s), |n| self.sheet_index(&n))?, a)));
        of(f).or_else(|| self.names.iter().find(|n| n.name.eq_ignore_ascii_case(f.rsplit('!').next().unwrap_or(f))).and_then(|n| of(&n.refers)))
    }
    fn spark_values(&self, s: usize, g: &Sparks, f: &str) -> Vec<Option<f64>> {
        let Some((at, a)) = self.spark_area(s, f) else { return vec![] };
        let x = &self.sheets[at];
        a.keys(at).take(20_000).filter(|(_, r, c)| g.hidden || !x.hidden.contains(r) && !x.hidden_cols.contains(c)).map(|k| match self.value(k) {
            Value::Num(n) => Some(*n),
            Value::Empty if g.empty == "zero" => Some(0.0),
            _ => None,
        }).collect()
    }
    /// The sparklines inside an area.
    pub(crate) fn sparks_in(&self, s: usize, rect: Rect) -> Vec<((u32, u32), Spark)> {
        let mut out = Vec::new();
        for (i, g) in self.sheets[s].sparks.iter().enumerate() {
            let here: Vec<_> = g.cells.iter().filter(|(k, _)| rect.contains(k.1, k.0)).collect();
            if here.is_empty() { continue; }
            // Only an axis that is the same for all needs the other sparklines.
            let all: Vec<f64> = if g.min == "group" || g.max == "group" { g.cells.values().flat_map(|f| self.spark_values(s, g, f)).flatten().collect() } else { vec![] };
            let end = |kind: &str, own: Option<f64>, f: fn(f64, f64) -> f64| match kind { "custom" => own, "group" => all.iter().copied().reduce(f), _ => None };
            let (min, max) = (end(&g.min, g.from, f64::min), end(&g.max, g.to, f64::max));
            for (&(c, r), f) in here { out.push(((r, c), Spark { group: i, values: self.spark_values(s, g, f), min, max })); }
        }
        out
    }
    /// The group of the sparkline in a cell, and the cells it draws.
    pub(crate) fn spark_at(&self, s: usize, r: u32, c: u32) -> Option<(usize, String)> { self.sheets[s].sparks.iter().enumerate().find_map(|(i, g)| g.cells.get(&(c, r)).map(|f| (i, f.clone()))) }

    /// The area around everything that a group draws.
    pub(crate) fn spark_block(&self, s: usize, i: usize) -> Option<String> {
        let l: Vec<(usize, Rect)> = self.sheets[s].sparks[i].cells.values().map(|f| self.spark_area(s, f)).collect::<Option<_>>()?;
        let a = l.iter().map(|x| x.1).reduce(|a, b| Rect { r0: a.r0.min(b.r0), c0: a.c0.min(b.c0), r1: a.r1.max(b.r1), c1: a.c1.max(b.c1) })?;
        l.iter().all(|x| x.0 == l[0].0).then(|| format!("{}!{}", formula::quote_sheet(&self.sheets[l[0].0].name), crate::xlsx::write_range(a, "")))
    }

    // ---- Changes ----

    /// Which cells each sparkline draws: one row or one column of the data for each place.
    fn deal(&self, s: usize, data: &str, places: &[(u32, u32)]) -> Result<Vec<String>, String> {
        let (on, mut d) = self.spark_area(s, data.trim().trim_start_matches('=')).ok_or("That is not a range. Type something like B2:F10.")?;
        if let Some(u) = self.sheets[on].used() { if d.rows() == MAX_ROWS { d.r1 = u.r1; } if d.cols() == MAX_COLS { d.c1 = u.c1; } }
        d.check_size()?;
        let n = places.len() as u32;
        let down = places.len() < 2 || places[0].0 != places[1].0;
        let name = |a: Rect| format!("{}!{}", formula::quote_sheet(&self.sheets[on].name), if a.rows() * a.cols() == 1 { formula::cell_name(a.r0, a.c0) } else { crate::xlsx::write_range(a, "") });
        if n == 1 && (d.rows() == 1 || d.cols() == 1) { return Ok(vec![name(d)]); }
        let (rows, cols) = (d.rows() == n && n > 1, d.cols() == n && n > 1);
        if rows && (down || !cols) { Ok((d.r0..=d.r1).map(|r| name(Rect { r0: r, r1: r, ..d })).collect()) }
        else if cols { Ok((d.c0..=d.c1).map(|c| name(Rect { c0: c, c1: c, ..d })).collect()) }
        else { Err(format!("The data has {} rows and {} columns, so the location needs one cell for each row or each column.", d.rows(), d.cols())) }
    }
    fn drop_sparks(&mut self, s: usize, gone: impl Fn(u32, u32) -> bool) {
        let l = &mut self.sheet_mut(s).sparks;
        for g in l.iter_mut() { g.cells.retain(|k, _| !gone(k.1, k.0)); }
        l.retain(|g| !g.cells.is_empty());
    }
    pub(crate) fn add_sparks(&mut self, s: usize, data: &str, at: Rect, kind: &str) -> Result<Done, String> {
        at.check()?;
        if at.rows() > 1 && at.cols() > 1 { return Err("The sparklines have to go in cells of a single row or column.".into()); }
        if at.rows() > 100_000 { return Err("Choose fewer cells for the sparklines.".into()); }
        if !matches!(kind, "line" | "column" | "stacked") { return Err("That kind of sparkline does not exist.".into()); }
        let places: Vec<(u32, u32)> = at.keys(s).map(|k| (k.1, k.2)).collect();
        let f = self.deal(s, data, &places)?;
        self.restyle((s, at.r0, at.c0), |wb| {
            wb.drop_sparks(s, |r, c| at.contains(r, c));
            wb.sheet_mut(s).sparks.push(Sparks { kind: kind.into(), cells: places.iter().map(|p| (p.1, p.0)).zip(f).collect(), ..Sparks::default() });
            Ok(())
        })?;
        Ok(Done { area: Some(at), ..Done::default() })
    }
    fn groups_in(&self, s: usize, l: &[Rect]) -> Result<Vec<usize>, String> {
        let found: Vec<usize> = self.sheets[s].sparks.iter().enumerate().filter(|(_, g)| g.cells.keys().any(|k| l.iter().any(|a| a.contains(k.1, k.0)))).map(|x| x.0).collect();
        if found.is_empty() { Err("There is no sparkline in the selected cells.".into()) } else { Ok(found) }
    }
    /// Changes the look of every group that has a cell in these areas.
    pub(crate) fn style_sparks(&mut self, s: usize, l: &[Rect], set: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
        let bad = || "That setting is not valid.".to_string();
        let mut new = Vec::new();
        for i in self.groups_in(s, l)? {
            let old = &self.sheets[s].sparks[i];
            let mut v = serde_json::to_value(old).map_err(|_| bad())?;
            for (k, x) in set {
                match (v.get_mut(k).ok_or_else(bad)?, x) { (serde_json::Value::Object(o), serde_json::Value::Object(n)) => o.extend(n.clone()), (o, x) => *o = x.clone() }
            }
            let g = Sparks { cells: old.cells.clone(), dates: old.dates.clone(), rest: old.rest.clone(), ..serde_json::from_value(v).map_err(|_| bad())? };
            let ends = |k: &str, v: Option<f64>| matches!(k, "individual" | "group") || k == "custom" && v.is_some_and(f64::is_finite);
            let inks = g.colors.iter().all(|(k, c)| INKS.iter().any(|i| i.0 == k) && c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()));
            if !inks || !ends(&g.min, g.from) || !ends(&g.max, g.to) || !matches!(g.kind.as_str(), "line" | "column" | "stacked") || !matches!(g.empty.as_str(), "gap" | "zero" | "span") || !(0.0..=1584.0).contains(&g.weight) { return Err(bad()); }
            if g.min == "custom" && g.max == "custom" && g.from >= g.to { return Err("The lowest value has to be below the highest one.".into()); }
            new.push((i, g));
        }
        self.restyle((s, l[0].r0, l[0].c0), |wb| { for (i, g) in new { wb.sheet_mut(s).sparks[i] = g; } Ok(()) })
    }
    /// Gives one sparkline, or its whole group, other data.
    pub(crate) fn spark_data(&mut self, s: usize, r: u32, c: u32, data: &str, group: bool) -> Result<(), String> {
        let (i, _) = self.spark_at(s, r, c).ok_or("There is no sparkline in that cell.")?;
        let mut places: Vec<(u32, u32)> = if group { self.sheets[s].sparks[i].cells.keys().map(|k| (k.1, k.0)).collect() } else { vec![(r, c)] };
        places.sort_unstable();
        let f = self.deal(s, data, &places)?;
        self.restyle((s, r, c), |wb| { wb.sheet_mut(s).sparks[i].cells.extend(places.iter().map(|p| (p.1, p.0)).zip(f)); Ok(()) })
    }
    pub(crate) fn clear_sparks(&mut self, s: usize, l: &[Rect], group: bool) -> Result<(), String> {
        let found = self.groups_in(s, l)?;
        self.restyle((s, l[0].r0, l[0].c0), |wb| {
            if group { let mut i = 0; wb.sheet_mut(s).sparks.retain(|_| { i += 1; !found.contains(&(i - 1)) }); } else { wb.drop_sparks(s, |r, c| l.iter().any(|a| a.contains(r, c))); }
            Ok(())
        })
    }
    /// Puts the selected sparklines in one group with the look of the first, or each in a group of its own.
    pub(crate) fn group_sparks(&mut self, s: usize, l: &[Rect], join: bool) -> Result<(), String> {
        let found = self.groups_in(s, l)?;
        self.restyle((s, l[0].r0, l[0].c0), |wb| {
            let all = &mut wb.sheet_mut(s).sparks;
            let mut out: Vec<Sparks> = Vec::new();
            for i in found {
                let inside: Vec<(u32, u32)> = all[i].cells.keys().filter(|k| l.iter().any(|a| a.contains(k.1, k.0))).copied().collect();
                for k in inside {
                    let f = all[i].cells.remove(&k).unwrap();
                    match out.first_mut().filter(|_| join) {
                        Some(g) => { g.cells.insert(k, f); }
                        None => { let mut g = Sparks { cells: BTreeMap::from([(k, f)]), ..all[i].clone() }; g.rest.0.iter_mut().for_each(|r| r.unset("xr2:uid")); out.push(g); }
                    }
                }
            }
            all.retain(|g| !g.cells.is_empty());
            all.extend(out);
            Ok(())
        })
    }

    /// The sparklines of some cells, to be put elsewhere with `lay_sparks`.
    pub(crate) fn lift_sparks(&self, s: usize, rect: Rect) -> Vec<(u32, u32, Sparks)> {
        self.sheets[s].sparks.iter().flat_map(|g| g.cells.iter().filter(|(k, _)| rect.contains(k.1, k.0)).map(|(k, f)| (k.1, k.0, Sparks { cells: BTreeMap::from([(*k, f.clone())]), ..g.clone() }))).collect()
    }
    /// Draws copies of sparklines in other cells, looking at other data in step. Those of one look come in one group,
    /// which is an existing one when the cells were filled.
    pub(crate) fn lay_sparks(&mut self, s: usize, l: Vec<(Sparks, (u32, u32), (u32, u32))>, fill: bool) {
        self.drop_sparks(s, |r, c| l.iter().any(|x| x.2 == (r, c)));
        let old = if fill { 0 } else { self.sheets[s].sparks.len() };
        for (g, from, to) in l {
            let f = g.cells.values().next().cloned().unwrap_or_default();
            let f = if from == to { f } else { formula::shift(&f, i64::from(to.0) - i64::from(from.0), i64::from(to.1) - i64::from(from.1)) };
            let all = &mut self.sheet_mut(s).sparks;
            let key = (to.1, to.0);
            let same = |x: &Sparks| Sparks { cells: BTreeMap::new(), ..x.clone() } == Sparks { cells: BTreeMap::new(), ..g.clone() };
            match all[old..].iter_mut().find(|x| same(x)) {
                Some(x) => { x.cells.insert(key, f); }
                None => { let mut n = Sparks { cells: BTreeMap::from([(key, f)]), ..g }; n.rest.0.iter_mut().for_each(|r| r.unset("xr2:uid")); all.push(n); }
            }
        }
    }
}
