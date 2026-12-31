//! What a sheet has besides cells: rules, checks, notes, links, merged cells, names, page setup and pictures.
use crate::data;
use crate::eval::{compare, to_num, wildcard};
use crate::formula::{self, Expr, Fix, Op as Cmp, Shift};
use crate::functions::meets;
use crate::structure::{shift_rect, Op};
use crate::value::{self, Align, ErrorKind, Format, NumFmt, Value};
use crate::workbook::{moved, Cell, CellView, Key, Rect, Sheet, Workbook, MAX_COLS, MAX_ROWS};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

// ---- Conditional formatting ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Rule {
    /// `op` is gt, ge, lt, le, eq, ne, between or notbetween; `a` and `b` are formulas without "=".
    Cell { op: String, a: String, #[serde(default)] b: String },
    /// `op` is contains, notcontains, begins or ends.
    Text { op: String, text: String },
    Duplicate { unique: bool },
    Top { n: u32, percent: bool, bottom: bool },
    Average { below: bool },
    Blank { not: bool },
    Error { not: bool },
    Formula { f: String },
    /// Bars from low to high. `negative` is the colour below zero (red if none), `axis` is "", middle or none; `at` holds the ends, if not automatic.
    Bars { color: String, #[serde(default)] negative: Option<String>, #[serde(default)] axis: String, #[serde(default)] at: Vec<Stop>, #[serde(default)] hide: bool },
    /// Two or three colours from the lowest value to the highest.
    Scale { colors: Vec<String>, #[serde(default)] at: Vec<Stop> },
    /// `set` is arrows, lights, flags, signs or bars, each with 3 steps. `at` says where each step starts, and `pick` which icon it has.
    Icons { set: String, reverse: bool, #[serde(default)] at: Vec<Stop>, #[serde(default)] pick: Vec<Option<(String, u8)>>, #[serde(default)] hide: bool },
    /// Something from an Excel file that is kept but not drawn.
    #[serde(skip_deserializing)]
    Other,
}
/// Where a bar, colour or icon starts. `kind` is Excel's word: num, percent, percentile, formula, min, max, autoMin or autoMax.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop { pub kind: String, #[serde(default)] pub at: String, /** Only values above it, not equal to it. */ #[serde(default)] pub over: bool }
/// A rule as it was in the file: in the older words, the newer ones or both, with its style and what was said about its place.
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Raw { pub main: Option<ooxml::Xml>, pub dxf: Option<ooxml::Xml>, pub ext: Option<ooxml::Xml>, pub host: Vec<(String, String)> }
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")] pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub color: Option<String>,
    pub bold: bool, pub italic: bool, pub underline: bool, pub strike: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cond {
    pub areas: Vec<Rect>, pub rule: Rule, #[serde(default)] pub look: Look,
    #[serde(default)] pub stop: bool,
    /// The rule as it was in the file, so that nothing of it is lost.
    #[serde(skip)] pub(crate) raw: Option<Arc<Raw>>,
}
/// How a cell looks because of its rules.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
pub struct Shown {
    #[serde(flatten)] pub look: Look,
    #[serde(skip_serializing_if = "Option::is_none")] pub bar: Option<Bar>,
    #[serde(skip_serializing_if = "Option::is_none")] pub icon: Option<(String, u8)>,
    /// Only the bar or the icon is shown, not the value.
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub hide: bool,
}
/// Where a bar starts and ends in its cell, from 0 to 1, and where the line at zero is.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
pub struct Bar { pub from: f64, pub to: f64, pub color: String, #[serde(skip_serializing_if = "Option::is_none")] pub axis: Option<f64> }
/// What a rule needs to know about all its cells.
#[derive(Clone, Default)]
pub(crate) struct Facts { min: f64, max: f64, nums: Vec<f64>, average: f64, limit: f64, counts: HashMap<String, u32> }

fn key(v: &Value) -> String { match v { Value::Text(s) => s.to_lowercase(), v => format!("{v:?}") } }
pub(crate) fn blend(a: &str, b: &str, t: f64) -> String {
    let part = |s: &str, i: usize| s.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(0) as f64;
    (0..3).map(|i| format!("{:02X}", (part(a, i * 2) + (part(b, i * 2) - part(a, i * 2)) * t).round() as u8)).collect()
}

impl Raw {
    /// Changes the formulas of a rule in the words of the file.
    fn fix(&mut self, how: &dyn Fn(&str) -> Option<String>) {
        for x in self.main.iter_mut().chain(&mut self.ext) {
            crate::carry::each_mut(x, &mut |e| if matches!(crate::carry::local(e), "f" | "formula") && e.elements().next().is_none() {
                if let Some(n) = how(&e.content()) { e.children = vec![ooxml::Node::Text(n)]; }
            });
        }
    }
}
impl Cond {
    fn home(&self) -> (u32, u32) { self.areas.iter().fold((u32::MAX, u32::MAX), |m, a| (m.0.min(a.r0), m.1.min(a.c0))) }
    /// Takes cells out of a rule. Its formulas are written for its first cell, so they follow when that changes.
    pub(crate) fn cut(&mut self, x: Rect) {
        let was = self.home();
        self.areas = self.areas.iter().flat_map(|a| cut_out(*a, x)).collect();
        let now = self.home();
        if self.areas.is_empty() || now == was { return; }
        let by = |f: &str| Some(formula::shift(f, i64::from(now.0) - i64::from(was.0), i64::from(now.1) - i64::from(was.1)));
        match &mut self.rule { Rule::Cell { a, b, .. } => for f in [a, b] { if !f.is_empty() { *f = by(f).unwrap(); } }, Rule::Formula { f } => *f = by(f).unwrap(), _ => {} }
        if let Some(raw) = &mut self.raw { let mut new = Raw::clone(raw); new.fix(&by); *raw = Arc::new(new); }
    }
}

impl Workbook {
    fn facts(&self, sheet: usize, i: usize) -> Arc<Facts> {
        let mut all = self.facts.borrow_mut();
        if all.0 != self.state_id { *all = (self.state_id, HashMap::new()); }
        if let Some(f) = all.1.get(&(sheet, i)) { return f.clone(); }
        let c = &self.sheets[sheet].conds[i];
        let mut f = Facts::default();
        let mut nums = Vec::new();
        let count = matches!(c.rule, Rule::Duplicate { .. });
        for a in &c.areas {
            self.for_each_in(sheet, *a, |_, v| {
                if let Value::Num(n) = v { nums.push(*n); }
                if count { *f.counts.entry(key(v)).or_default() += 1; }
            });
        }
        nums.sort_by(f64::total_cmp);
        if let (Some(lo), Some(hi)) = (nums.first(), nums.last()) {
            (f.min, f.max) = (*lo, *hi);
            f.average = nums.iter().sum::<f64>() / nums.len() as f64;
            if let Rule::Top { n, percent, bottom } = c.rule {
                let k = if percent { (nums.len() as f64 * f64::from(n) / 100.0).floor().max(1.0) as usize } else { n as usize }.clamp(1, nums.len());
                f.limit = if bottom { nums[k - 1] } else { nums[nums.len() - k] };
            }
        } else { (f.min, f.max, f.average, f.limit) = (f64::NAN, f64::NAN, f64::NAN, f64::NAN); }
        f.nums = nums;
        let f = Arc::new(f);
        all.1.insert((sheet, i), f.clone());
        f
    }

    /// The look that conditional formatting gives a cell, if any.
    pub(crate) fn shown(&self, sheet: usize, r: u32, c: u32) -> Option<Shown> {
        let s = &self.sheets[sheet];
        let mut out: Option<Shown> = None;
        let v = self.value((sheet, r, c));
        for (i, cond) in s.conds.iter().enumerate() {
            if !cond.areas.iter().any(|a| a.contains(r, c)) { continue; }
            let origin = cond.home();
            let formula = |f: &str| match formula::parse(f) {
                Ok(Expr::Num(n)) => Value::Num(n), Ok(Expr::Text(t)) => Value::Text(t), Err(_) => Value::Err(ErrorKind::Name),
                Ok(e) => { let e = if (r, c) == origin { e } else { formula::parse(&formula::shift(f, i64::from(r) - i64::from(origin.0), i64::from(c) - i64::from(origin.1))).unwrap_or(e) }; self.work((sheet, r, c), &e) }
            };
            // The number at which a bar, colour or icon starts.
            let level = |f: &Facts, s: &Stop| -> f64 {
                let n = || match formula(&s.at) { Value::Num(n) => n, _ => f64::NAN };
                match s.kind.as_str() {
                    "min" => f.min, "max" => f.max, "autoMin" => f.min.min(0.0), "autoMax" => f.max.max(0.0),
                    "percent" => f.min + (f.max - f.min) * n() / 100.0,
                    "percentile" => {
                        let x = (n() / 100.0).clamp(0.0, 1.0) * f.nums.len().saturating_sub(1) as f64;
                        let get = |i: f64| f.nums.get(i as usize).copied().unwrap_or(f64::NAN);
                        get(x.floor()) + (get(x.ceil()) - get(x.floor())) * x.fract()
                    }
                    _ => n(),
                }
            };
            let stop = |kind: &str, at: &str| Stop { kind: kind.into(), at: at.into(), over: false };
            let text = || value::display(v, &self.format((sheet, r, c))).to_lowercase();
            let empty = matches!(v, Value::Empty) || *v == Value::Text(String::new());
            let hit = match &cond.rule {
                Rule::Cell { op, a, b } => !matches!(v, Value::Err(_)) && !(empty && op != "eq" && op != "ne") && {
                    let x = formula(a);
                    match op.as_str() {
                        "between" | "notbetween" => { let y = formula(b); let (lo, hi) = if compare(&x, &y).is_gt() { (y, x) } else { (x, y) }; (compare(v, &lo).is_ge() && compare(v, &hi).is_le()) == (op == "between") }
                        op => cmp(op).is_some_and(|op| meets(op, v, &x)),
                    }
                },
                Rule::Text { op, text: t } => { let (s, t) = (text(), t.to_lowercase()); match op.as_str() { "contains" => s.contains(&t), "notcontains" => !s.contains(&t), "begins" => s.starts_with(&t), _ => s.ends_with(&t) } }
                Rule::Duplicate { unique } => !empty && (self.facts(sheet, i).counts.get(&key(v)).copied().unwrap_or(0) > 1) != *unique,
                Rule::Top { bottom, .. } => matches!(v, Value::Num(n) if if *bottom { *n <= self.facts(sheet, i).limit } else { *n >= self.facts(sheet, i).limit }),
                Rule::Average { below } => matches!(v, Value::Num(n) if if *below { *n < self.facts(sheet, i).average } else { *n > self.facts(sheet, i).average }),
                Rule::Blank { not } => empty != *not,
                Rule::Error { not } => matches!(v, Value::Err(_)) != *not,
                Rule::Formula { f } => matches!(formula(f), Value::Bool(true)) || matches!(formula(f), Value::Num(n) if n != 0.0),
                Rule::Bars { color, negative, axis, at, hide } => {
                    if let Value::Num(n) = v {
                        let f = self.facts(sheet, i);
                        let (lo, hi) = if at.len() == 2 { (level(&f, &at[0]), level(&f, &at[1])) } else { (f.min.min(0.0), f.max.max(0.0)) };
                        let part = |x: f64| if hi > lo { ((x - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 1.0 };
                        // The line at zero that bars start from.
                        let zero = match axis.as_str() { "none" => 0.0, "middle" => 0.5, _ if lo < 0.0 => part(0.0), _ => 0.0 };
                        let end = if axis == "middle" { let m = lo.abs().max(hi.abs()); if m > 0.0 { 0.5 + (n / m).clamp(-1.0, 1.0) / 2.0 } else { 0.5 } } else { part(*n) };
                        let o = out.get_or_insert_default();
                        if o.bar.is_none() && !lo.is_nan() && !hi.is_nan() {
                            let color = if *n < 0.0 { negative.clone().unwrap_or_else(|| "FF0000".into()) } else { color.clone() };
                            o.bar = Some(Bar { from: zero.min(end), to: zero.max(end), color, axis: (zero > 0.0).then_some(zero) });
                            o.hide |= hide;
                        }
                    }
                    false
                }
                Rule::Scale { colors, at } => {
                    if let (Value::Num(n), true) = (v, colors.len() >= 2) {
                        let f = self.facts(sheet, i);
                        let l: Vec<f64> = if at.len() == colors.len() { at.iter().map(|s| level(&f, s)).collect() } else if colors.len() == 2 { vec![f.min, f.max] } else { vec![f.min, level(&f, &stop("percentile", "50")), f.max] };
                        if l.iter().all(|x| !x.is_nan()) {
                            let k = usize::from(l.len() > 2 && *n > l[1]);
                            let t = if l[k + 1] > l[k] { ((n - l[k]) / (l[k + 1] - l[k])).clamp(0.0, 1.0) } else if l.len() > 2 { 1.0 - k as f64 } else { 0.5 };
                            out.get_or_insert_default().look.fill.get_or_insert(blend(&colors[k], &colors[k + 1], t));
                        }
                    }
                    false
                }
                Rule::Icons { set, reverse, at, pick, hide } => {
                    if let Value::Num(n) = v {
                        let f = self.facts(sheet, i);
                        let on = |k: usize| { let s = at.get(k).cloned().unwrap_or_else(|| stop("percent", ["0", "33", "67"][k])); let l = level(&f, &s); if s.over { *n > l } else { *n >= l } };
                        let k = if on(2) { 2 } else { u8::from(on(1)) };
                        let icon = if pick.len() == 3 { pick[usize::from(k)].clone() } else { Some((set.clone(), if *reverse { 2 - k } else { k })) };
                        let o = out.get_or_insert_default();
                        if o.icon.is_none() { o.icon = icon; o.hide |= hide; }
                    }
                    false
                }
                Rule::Other => false,
            };
            if !hit { continue; }
            // The first rule wins where two set the same thing.
            let (o, l) = (&mut out.get_or_insert_default().look, &cond.look);
            if o.fill.is_none() { o.fill.clone_from(&l.fill); }
            if o.color.is_none() { o.color.clone_from(&l.color); }
            o.bold |= l.bold; o.italic |= l.italic; o.underline |= l.underline; o.strike |= l.strike;
            if cond.stop { break; }
        }
        out
    }

    /// Adds a rule in front of the others (`index` None) or replaces one.
    pub fn set_cond(&mut self, sheet: usize, index: Option<usize>, mut cond: Cond) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if cond.areas.is_empty() { return Err("Select the cells to format first.".into()); }
        for a in &cond.areas { a.check()?; }
        let formulas: Vec<&String> = match &cond.rule { Rule::Cell { op, a, b } => if op.contains("between") { vec![a, b] } else { vec![a] }, Rule::Formula { f } => vec![f], _ => vec![] };
        for f in formulas { if f.trim().is_empty() { return Err("Type a value or a formula for the rule.".into()); } formula::parse(f)?; }
        if index.is_some_and(|i| i >= self.sheets[sheet].conds.len()) { return Err("That rule no longer exists.".into()); }
        let bad = |s: &Stop| !matches!(s.kind.as_str(), "min" | "max" | "autoMin" | "autoMax") && (s.at.trim().is_empty() || formula::parse(&s.at).is_err());
        if let Rule::Bars { at, .. } | Rule::Scale { at, .. } | Rule::Icons { at, .. } = &cond.rule { if at.iter().any(bad) { return Err("Type a number or a formula for each step.".into()); } }
        cond.raw = None;
        if matches!(cond.rule, Rule::Bars { .. } | Rule::Scale { .. } | Rule::Icons { .. }) { cond.look = Look::default(); }
        let at = (sheet, cond.areas[0].r0, cond.areas[0].c0);
        self.restyle(at, |wb| { let l = &mut wb.sheet_mut(sheet).conds; match index { Some(i) => l[i] = cond, None => l.insert(0, cond) } Ok(()) })
    }
    pub fn delete_cond(&mut self, sheet: usize, index: usize) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if index >= self.sheets[sheet].conds.len() { return Err("That rule no longer exists.".into()); }
        self.restyle((sheet, 0, 0), |wb| { wb.sheet_mut(sheet).conds.remove(index); Ok(()) })
    }
    pub fn move_cond(&mut self, sheet: usize, index: usize, up: bool) -> Result<(), String> {
        self.check_sheet(sheet)?;
        let n = self.sheets[sheet].conds.len();
        let to = if up { index.checked_sub(1) } else { Some(index + 1) }.filter(|t| *t < n && index < n);
        let Some(to) = to else { return Ok(()) };
        self.restyle((sheet, 0, 0), |wb| { wb.sheet_mut(sheet).conds.swap(index, to); Ok(()) })
    }
    /// Takes the rules off some cells, or off the whole sheet.
    pub fn clear_conds(&mut self, sheet: usize, rect: Option<Rect>) -> Result<(), String> {
        self.check_sheet(sheet)?;
        self.restyle((sheet, 0, 0), |wb| {
            let l = &mut wb.sheet_mut(sheet).conds;
            match rect { None => l.clear(), Some(x) => { for c in l.iter_mut() { c.cut(x); } l.retain(|c| !c.areas.is_empty()); } }
            Ok(())
        })
    }
}
fn cmp(op: &str) -> Option<Cmp> { Some(match op { "gt" => Cmp::Gt, "ge" => Cmp::Ge, "lt" => Cmp::Lt, "le" => Cmp::Le, "eq" => Cmp::Eq, "ne" => Cmp::Ne, _ => return None }) }
/// What is left of `a` without `x`, as up to four rectangles.
pub(crate) fn cut_out(a: Rect, x: Rect) -> Vec<Rect> {
    if x.r0 > a.r1 || x.r1 < a.r0 || x.c0 > a.c1 || x.c1 < a.c0 { return vec![a]; }
    let mut out = Vec::new();
    if x.r0 > a.r0 { out.push(Rect { r1: x.r0 - 1, ..a }); }
    if x.r1 < a.r1 { out.push(Rect { r0: x.r1 + 1, ..a }); }
    let (r0, r1) = (a.r0.max(x.r0), a.r1.min(x.r1));
    if x.c0 > a.c0 { out.push(Rect { r0, r1, c0: a.c0, c1: x.c0 - 1 }); }
    if x.c1 < a.c1 { out.push(Rect { r0, r1, c0: x.c1 + 1, c1: a.c1 }); }
    out
}

// ---- Data validation ----

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Check {
    pub areas: Vec<Rect>,
    /// any, list, whole, decimal, date, time, length or custom.
    pub kind: String,
    pub op: String, pub a: String, pub b: String,
    pub blank: bool, pub dropdown: bool,
    /// stop, warning or information.
    pub style: String,
    pub title: String, pub error: String, pub hint_title: String, pub hint: String,
}
#[derive(Serialize, Debug, PartialEq)]
pub struct Refusal { pub style: String, pub title: String, pub text: String }

impl Workbook {
    fn check_at(&self, (s, r, c): Key) -> Option<&Check> { self.sheets.get(s)?.checks.iter().find(|x| x.areas.iter().any(|a| a.contains(r, c))) }
    fn check_formula(&self, k: Key, ch: &Check, f: &str) -> Value {
        let (r0, c0) = ch.areas.iter().fold((u32::MAX, u32::MAX), |m, a| (m.0.min(a.r0), m.1.min(a.c0)));
        match formula::parse(&formula::shift(f, i64::from(k.1) - i64::from(r0), i64::from(k.2) - i64::from(c0))) { Ok(e) => self.work(k, &e), Err(_) => Value::Err(ErrorKind::Name) }
    }
    /// The items of a cell's drop-down list.
    pub fn choices(&self, k: Key) -> Option<Vec<String>> {
        let ch = self.check_at(k).filter(|c| c.kind == "list")?;
        if let Some(l) = ch.a.strip_prefix('"').and_then(|l| l.strip_suffix('"')) { return Some(l.split(',').map(|x| x.trim().replace("\"\"", "\"")).collect()); }
        let f = formula::shift(&ch.a, i64::from(k.1) - i64::from(ch.areas[0].r0), i64::from(k.2) - i64::from(ch.areas[0].c0));
        let mut e = formula::parse(&f).ok()?;
        for _ in 0..8 { match &e { Expr::Name(n) => e = (*self.name_expr(n, k.0)?).clone(), _ => break } }
        let cache = Default::default();
        let ctx = crate::eval::Ctx::new(self, k.0, (k.1, k.2), 0.0, &cache);
        let v = ctx.ev(&e);
        if let crate::eval::Val::Area(s, a) = &v {
            let a = ctx.trim(*s, *a);
            return Some(a.keys(*s).map(|k| self.display(k)).filter(|t| !t.is_empty()).take(5000).collect());
        }
        Some(ctx.grid(&v).ok()?.v.iter().map(|v| value::display(v, &Format::default())).filter(|t| !t.is_empty()).collect())
    }
    /// Why the cell does not accept this, if it does not.
    pub fn refuses(&self, k: Key, input: &str) -> Option<Refusal> {
        let at = k;
        let ch = self.check_at(k)?;
        if input.trim().is_empty() || ch.kind == "any" { return None; }
        let typed = Cell::from_input(input, Format::default());
        let v = match &typed.formula { Some(e) => self.work(k, e), None => typed.value };
        let num = to_num(&v).ok().filter(|_| matches!(v, Value::Num(_)));
        let ok = match ch.kind.as_str() {
            "list" => { let text = value::display(&v, &typed.fmt); self.choices(k)?.iter().any(|c| *c == text || *c == input.trim() || matches!((&v, value::parse_number(c)), (Value::Num(a), Some((b, _))) if *a == b)) }
            // The formula looks at the cell itself, so the new value has to be there first.
            "custom" => {
                let mut wb = self.twin();
                wb.sheet_mut(k.0).cells.insert((k.2, k.1), Cell { input: input.into(), value: v, ..Cell::default() });
                matches!(wb.check_formula(k, ch, &ch.a), Value::Bool(true) | Value::Num(1.0))
            }
            kind => {
                let x = if kind == "length" { Some(value::display(&v, &typed.fmt).chars().count() as f64) } else { num.filter(|n| kind != "whole" || n.fract() == 0.0) };
                x.is_some_and(|x| {
                    let x = Value::Num(x);
                    let a = self.check_formula(k, ch, &ch.a);
                    if ch.op.contains("between") { (compare(&x, &a).is_ge() && compare(&x, &self.check_formula(k, ch, &ch.b)).is_le()) == (ch.op == "between") } else { cmp(&ch.op).is_none_or(|op| meets(op, &x, &a)) }
                })
            }
        };
        if ok { return None; }
        let text = if !ch.error.is_empty() { ch.error.clone() } else { match ch.kind.as_str() {
            "list" => "Pick one of the items in this cell's list.".into(),
            "custom" => "This value does not meet the rule set for this cell.".into(),
            k => {
                let what = match k { "whole" => "a whole number", "decimal" => "a number", "date" => "a date", "time" => "a time", _ => "a text whose length is" };
                let words = match ch.op.as_str() { "between" => "between", "notbetween" => "not between", "gt" => "greater than", "ge" => "at least", "lt" => "less than", "le" => "at most", "eq" => "equal to", _ => "other than" };
                let show = |f: &str| { let v = self.check_formula(at, ch, f); value::display(&v, &Format { num: if k == "date" { NumFmt::Date } else { NumFmt::General }, ..Format::default() }) };
                if ch.op.contains("between") { format!("Type {what} {words} {} and {}.", show(&ch.a), show(&ch.b)) } else { format!("Type {what} {words} {}.", show(&ch.a)) }
            }
        } };
        Some(Refusal { style: if ch.style.is_empty() { "stop".into() } else { ch.style.clone() }, title: if ch.title.is_empty() { "That value is not allowed here".into() } else { ch.title.clone() }, text })
    }

    /// Sets the rule for some cells; None takes it away.
    pub fn set_check(&mut self, sheet: usize, rect: Rect, check: Option<Check>) -> Result<(), String> {
        self.check_sheet(sheet)?;
        rect.check()?;
        if let Some(c) = &check {
            if !matches!(c.kind.as_str(), "any" | "list" | "whole" | "decimal" | "date" | "time" | "length" | "custom") { return Err("That kind of rule does not exist.".into()); }
            if c.kind != "any" { if c.a.trim().is_empty() || c.op.contains("between") && c.kind != "list" && c.kind != "custom" && c.b.trim().is_empty() { return Err("Fill in every value of the rule.".into()); } formula::parse(&c.a)?; if !c.b.is_empty() { formula::parse(&c.b)?; } }
            if c.kind == "list" && c.a.starts_with('"') && c.a.len() > 257 { return Err("The list is too long to type in. Put the items in cells and select those instead.".into()); }
        }
        self.restyle((sheet, rect.r0, rect.c0), |wb| {
            let l = &mut wb.sheet_mut(sheet).checks;
            for c in l.iter_mut() { c.areas = c.areas.iter().flat_map(|a| cut_out(*a, rect)).collect(); }
            l.retain(|c| !c.areas.is_empty());
            if let Some(mut c) = check { c.areas = vec![rect]; if c.op.is_empty() { c.op = "between".into(); } if c.style.is_empty() { c.style = "stop".into(); } l.push(c); }
            Ok(())
        })
    }
}

// ---- Names ----

#[derive(Clone, Debug)]
pub struct Name {
    pub name: String,
    /// A formula without "=", usually cells with their sheet.
    pub refers: String,
    /// The sheet it belongs to; None for the whole workbook.
    pub scope: Option<String>,
    pub(crate) hidden: bool,
    pub(crate) expr: Arc<Expr>,
}
impl Name {
    pub(crate) fn new(name: &str, refers: &str, scope: Option<String>, hidden: bool) -> Name { Name { name: name.into(), refers: refers.into(), scope, hidden, expr: Arc::new(formula::parse(refers).unwrap_or(Expr::Err(ErrorKind::Name))) } }
}
#[derive(Serialize)]
pub struct NameView { pub name: String, pub refers: String, pub scope: Option<String>, pub value: String, pub area: Option<(usize, Rect)> }

impl Workbook {
    pub(crate) fn name_expr(&self, n: &str, sheet: usize) -> Option<Arc<Expr>> {
        if self.names.is_empty() { return None; }
        let home = self.sheets.get(sheet).map(|s| &s.name);
        let same = |x: &&Name| x.name.eq_ignore_ascii_case(n) || x.name.to_lowercase() == n.to_lowercase();
        self.names.iter().filter(same).find(|x| x.scope.is_some() && x.scope.as_ref() == home).or_else(|| self.names.iter().filter(same).find(|x| x.scope.is_none())).map(|x| x.expr.clone())
    }
    pub fn names(&self) -> Vec<NameView> {
        self.names.iter().filter(|n| !n.hidden && !(n.name.starts_with("Slicer_") && n.refers == "#N/A")).map(|n| {
            let area = match &*n.expr { Expr::Area(a) => a.sheet.as_ref().and_then(|s| self.sheet_index(s)).map(|s| (s, a.rect())), _ => None };
            let value = match area { Some((s, a)) if a.rows() * a.cols() > 1 => { let u = self.extent(s); a.keys(s).take_while(|k| k.1 <= u.0).take(4).map(|k| self.display(k)).collect::<Vec<_>>().join(", ") } _ => value::display(&self.work((0, 0, 0), &n.expr), &Format::default()) };
            NameView { name: n.name.clone(), refers: n.refers.clone(), scope: n.scope.clone(), value, area }
        }).collect()
    }
    /// Gives cells or a value a name to use in formulas; `old` is the name being changed.
    pub fn set_name(&mut self, sheet: usize, old: Option<&str>, name: &str, refers: &str) -> Result<(), String> {
        self.check_sheet(sheet)?;
        let name = name.trim();
        let good = name.starts_with(|c: char| c.is_alphabetic() || c == '_') && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') && name.chars().count() <= 255
            && matches!(formula::parse(name), Ok(Expr::Name(_)));
        if !good { return Err("A name starts with a letter, has no spaces, and cannot look like a cell such as A1.".into()); }
        if old.is_none_or(|o| !o.eq_ignore_ascii_case(name)) && self.names.iter().any(|n| n.scope.is_none() && n.name.eq_ignore_ascii_case(name)) { return Err("That name is already used. Pick another one.".into()); }
        let refers = refers.trim().trim_start_matches('=');
        formula::parse(refers)?;
        let refers = formula::qualify(refers, &self.sheets[sheet].name);
        let new = Name::new(name, &refers, None, false);
        self.change((sheet, 0, 0), |wb| {
            match old.and_then(|o| wb.names.iter().position(|n| n.scope.is_none() && n.name.eq_ignore_ascii_case(o))) { Some(i) => wb.names[i] = new, None => wb.names.push(new) }
            wb.names.sort_by_key(|n| n.name.to_lowercase());
            Ok(())
        })
    }
    pub fn delete_name(&mut self, name: &str) -> Result<(), String> {
        let Some(i) = self.names.iter().position(|n| n.name.eq_ignore_ascii_case(name)) else { return Err("That name no longer exists.".into()) };
        self.change((0, 0, 0), |wb| { wb.names.remove(i); Ok(()) })
    }
}

// ---- Page setup and pictures ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub landscape: bool,
    /// Excel's paper number: 9 is A4, 1 is US Letter, 8 is A3, 11 is A5, 5 is Legal.
    pub paper: u32,
    /// Left, right, top and bottom, in inches.
    pub margins: [f64; 4],
    /// Percent; used when neither fit is set.
    pub scale: u32,
    /// How many pages wide and tall to fit on; 0 is as many as needed.
    pub fit: Option<(u32, u32)>,
    /// `center` is across the page, `middle` down it.
    pub gridlines: bool, pub headings: bool, pub center: bool, #[serde(default)] pub middle: bool,
    pub area: Option<Rect>,
    pub title_rows: Option<(u32, u32)>, #[serde(default)] pub title_cols: Option<(u32, u32)>,
    pub header: String, pub footer: String,
    /// Rows and columns that start a new page.
    pub breaks: BTreeSet<u32>, #[serde(default)] pub col_breaks: BTreeSet<u32>,
}
impl Default for Page {
    fn default() -> Self { Page { landscape: false, paper: 9, margins: [0.7, 0.7, 0.75, 0.75], scale: 100, fit: None, gridlines: false, headings: false, center: false, middle: false, area: None, title_rows: None, title_cols: None, header: String::new(), footer: String::new(), breaks: BTreeSet::new(), col_breaks: BTreeSet::new() } }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Picture {
    pub r: u32, pub c: u32, pub dx: u32, pub dy: u32, pub w: u32, pub h: u32,
    pub name: String,
    #[serde(skip)] pub data: Arc<Vec<u8>>,
    #[serde(skip)] pub from: crate::drawing::Source,
}

/// One change to a sheet, as asked by the user interface.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Task {
    /// `mode` is center, merge, across or none.
    Merge { rect: Rect, mode: String },
    /// `px` None sets the usual size again.
    Widths { c0: u32, c1: u32, px: Option<f64> },
    Heights { r0: u32, r1: u32, px: Option<f64> },
    /// Different sizes at once, as when fitting several columns to their contents.
    Fit { rows: bool, sizes: Vec<(u32, f64)> },
    HideCols { c0: u32, c1: u32, hide: bool },
    Group { rows: bool, a: u32, b: u32, on: bool },
    /// None is the whole sheet.
    ClearOutline { rect: Option<Rect> },
    Fold { rows: bool, at: u32, level: u8, hide: bool }, FoldTo { rows: bool, level: u8 },
    Detail { rows: bool, a: u32, b: u32, show: bool },
    OutlineSides { above: bool, left: bool },
    Subtotal(crate::outline::Subtotals), RemoveSubtotals { rect: Rect },
    /// `data` is a range, on another sheet if it says so. `kind` is line, column or stacked (win/loss).
    Spark { data: String, at: Rect, kind: String },
    /// Changes what `set` names for every group with a cell in these areas.
    SparkStyle { areas: Vec<Rect>, set: serde_json::Map<String, serde_json::Value> },
    SparkData { r: u32, c: u32, data: String, group: bool },
    ClearSpark { areas: Vec<Rect>, group: bool }, GroupSpark { areas: Vec<Rect>, on: bool },
    Note { r: u32, c: u32, text: Option<String> },
    Link { r: u32, c: u32, to: Option<String>, text: Option<String> },
    TabColor { color: Option<String> },
    Conceal { hide: bool },
    MoveSheet { to: usize },
    Duplicate,
    Page { page: Page },
    /// `allow` names what stays possible, as in the file. To take the protection off its password is needed, if it has one.
    Protect { on: bool, #[serde(default)] allow: Option<std::collections::BTreeSet<String>>, #[serde(default)] password: String },
    ProtectBook { on: bool, #[serde(default)] password: String },
    Gridlines { on: bool }, Headings { on: bool },
    MovePicture { index: usize, r: u32, c: u32, dx: u32, dy: u32, w: u32, h: u32 },
    DeletePicture { index: usize },
    /// Without an index it is a new one.
    SetShape { index: Option<usize>, shape: crate::shapes::Shape }, DeleteShape { index: usize },
    Cond { index: Option<usize>, cond: Cond },
    DeleteCond { index: usize },
    MoveCond { index: usize, up: bool },
    ClearConds { rect: Option<Rect> },
    Check { rect: Rect, check: Option<Check> },
    SetName { old: Option<String>, name: String, refers: String },
    DeleteName { name: String },
    SortBy { rect: Rect, keys: Vec<(u32, bool)>, headings: bool },
    Dedupe { rect: Rect, cols: Vec<u32>, headings: bool },
    /// Flash Fill of the column this cell is in.
    Flash { r: u32, c: u32 },
    /// At a separator, or with `cuts` after so many letters.
    Split { rect: Rect, by: String, merge: bool, #[serde(default)] cuts: Vec<usize> },
    /// Shows only the rows of a list that meet the criteria written in cells, or copies them to another place.
    AdvancedFilter { rect: Rect, criteria: String, to: Option<String>, unique: bool },
    /// Makes a table with one of Excel's styles. Without headings it gets a row for them.
    Table { rect: Rect, style: String, header: bool },
    SetList { index: usize, set: crate::lists::ListSet },
    /// Inserts or deletes cells; the others move down, or with `rows` false to the side.
    Cells { rect: Rect, rows: bool, delete: bool },
    FilterRule { col: u32, op: String, a: String, b: String },
    Goal { r: u32, c: u32, value: f64, by_r: u32, by_c: u32 },
    /// `source` is a table, a name or cells. `to` None puts it on a new sheet.
    Pivot { source: String, to: Option<String> },
    SetPivot { index: usize, set: serde_json::Map<String, serde_json::Value> },
    PivotField { index: usize, field: usize, set: serde_json::Map<String, serde_json::Value> },
    /// None refreshes all of the workbook.
    Refresh { index: Option<usize> },
    PivotSource { index: usize, source: String }, PivotGroup { index: usize, field: usize, by: std::collections::BTreeSet<crate::pivot::By> },
    PivotMove { index: usize, to: String }, DeletePivot { index: usize }, PivotDetail { r: u32, c: u32 },
    PivotSlicers { index: usize, fields: Vec<usize>, x: u32, y: u32 },
    /// Makes a PivotTable from a summary of an older version.
    ConvertSummary,
    /// A slicer for each of these columns of a table, counted from its first one.
    Slicers { list: usize, cols: Vec<u32>, x: u32, y: u32 },
    SetSlicer { index: usize, set: serde_json::Map<String, serde_json::Value> }, DeleteSlicer { index: usize },
    /// Shows only the rows with these values, or all; with `flip` these values change between shown and hidden.
    Slice { index: usize, pick: Option<std::collections::BTreeSet<String>>, #[serde(default)] flip: bool },
    ListRow { index: usize }, ListName { index: usize, name: String }, ListTotals { index: usize, on: bool }, ListSize { index: usize, rect: Rect }, ListDrop { index: usize },
    Clear { rect: Rect, what: String },
}

impl Workbook {
    /// Runs a task on a sheet. Returns a message or a position when there is something to say.
    pub fn task(&mut self, s: usize, t: Task) -> Result<Done, String> {
        self.check_sheet(s)?;
        let done = |x: Result<(), String>| x.map(|()| Done::default());
        let at = |x: Result<(usize, Rect), String>| x.map(|(s, a)| Done { sheet: Some(s), area: Some(a), ..Done::default() });
        match t {
            Task::Merge { rect, mode } => done(self.merge(s, rect, &mode)),
            Task::Widths { c0, c1, px } => {
                if c0 > c1 || c1 >= MAX_COLS { return Err("That column does not exist.".into()); }
                done(self.restyle((s, 0, c0), |wb| { let w = &mut wb.sheet_mut(s).widths; for c in c0..=c1 { match px { Some(p) => { w.insert(c, p.clamp(8.0, 1800.0)); } None => { w.remove(&c); } } } Ok(()) }))
            }
            Task::Heights { r0, r1, px } => {
                if r0 > r1 || r1 >= MAX_ROWS { return Err("That row does not exist.".into()); }
                if r1 - r0 > 200_000 { return Err("Select up to 200,000 rows to change their height.".into()); }
                done(self.restyle((s, r0, 0), |wb| { let h = &mut wb.sheet_mut(s).heights; for r in r0..=r1 { match px { Some(p) => { h.insert(r, p.clamp(4.0, 545.0)); } None => { h.remove(&r); } } } Ok(()) }))
            }
            Task::Fit { rows, sizes } => done(self.restyle((s, 0, 0), |wb| {
                let x = wb.sheet_mut(s);
                for (i, px) in sizes { if rows { x.heights.insert(i.min(MAX_ROWS - 1), px.clamp(4.0, 545.0)); } else { x.widths.insert(i.min(MAX_COLS - 1), px.clamp(24.0, 1800.0)); } }
                Ok(())
            })),
            Task::HideCols { c0, c1, hide } => {
                if c0 > c1 || c1 >= MAX_COLS { return Err("That column does not exist.".into()); }
                if hide && c1 - c0 > 1000 { return Err("Select fewer columns to hide.".into()); }
                done(self.restyle((s, 0, c0), |wb| { let h = &mut wb.sheet_mut(s).hidden_cols; if hide { h.extend(c0..=c1); } else { h.retain(|c| !(c0..=c1).contains(c)); } Ok(()) }))
            }
            Task::Group { rows, a, b, on } => done(self.group(s, rows, a, b, on)),
            Task::ClearOutline { rect } => done(self.ungroup_all(s, rect)),
            Task::Fold { rows, at, level, hide } => done(self.fold(s, rows, at, level, hide)),
            Task::FoldTo { rows, level } => done(self.fold_to(s, rows, level)),
            Task::Detail { rows, a, b, show } => done(self.detail(s, rows, a, b, show)),
            Task::OutlineSides { above, left } => done(self.outline_sides(s, above, left)),
            Task::Subtotal(q) => self.subtotal(s, q),
            Task::RemoveSubtotals { rect } => self.remove_subtotals(s, rect),
            Task::Spark { data, at, kind } => self.add_sparks(s, &data, at, &kind),
            Task::SparkStyle { areas, set } => done(self.style_sparks(s, &areas, &set)),
            Task::SparkData { r, c, data, group } => done(self.spark_data(s, r, c, &data, group)),
            Task::ClearSpark { areas, group } => done(self.clear_sparks(s, &areas, group)),
            Task::GroupSpark { areas, on } => done(self.group_sparks(s, &areas, on)),
            Task::Note { r, c, text } => done(self.restyle((s, r, c), |wb| { let n = &mut wb.sheet_mut(s).notes; match text.filter(|t| !t.trim().is_empty()) { Some(t) => { n.insert((c, r), t); } None => { n.remove(&(c, r)); } } Ok(()) })),
            Task::Link { r, c, to, text } => {
                if let Some(t) = &to { let l = t.to_lowercase(); if !(l.starts_with('#') || ["http://", "https://", "mailto:"].iter().any(|p| l.starts_with(p))) { return Err("A link starts with https://, http:// or mailto:, or with # for a place in this workbook.".into()); } }
                done(self.change((s, r, c), |wb| {
                    let on = to.is_some();
                    match to { Some(t) => { wb.sheet_mut(s).links.insert((c, r), t); } None => { wb.sheet_mut(s).links.remove(&(c, r)); } }
                    let mut x = wb.cell((s, r, c)).cloned().unwrap_or_default().typed();
                    if let Some(t) = text.filter(|t| *t != x.input && !(x.input.is_empty() && t.is_empty())) { x = Cell::from_input(&t, x.fmt); }
                    (x.fmt.underline, x.fmt.color) = (on, on.then(|| "0563C1".into()));
                    wb.put((s, r, c), Some(x).filter(|x| !x.is_blank()));
                    Ok(())
                }))
            }
            Task::TabColor { color } => { if color.as_ref().is_some_and(|c| c.len() != 6 || !c.bytes().all(|b| b.is_ascii_hexdigit())) { return Err("That colour is not valid.".into()); } done(self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).tab = color; Ok(()) })) }
            Task::Conceal { hide } => {
                if hide && self.sheets.iter().enumerate().all(|(i, x)| i == s || x.concealed) { return Err("A workbook needs at least one sheet that can be seen.".into()); }
                done(self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).concealed = hide; Ok(()) }))
            }
            Task::MoveSheet { to } => {
                let to = to.min(self.sheets.len() - 1);
                if to != s { self.change((to, 0, 0), |wb| { let x = wb.sheets.remove(s); wb.sheets.insert(to, x); wb.ops.push(Op::Move(s, to)); Ok(()) })?; }
                Ok(Done { sheet: Some(to), ..Done::default() })
            }
            Task::Duplicate => {
                let old = self.sheets[s].name.clone();
                let stem: String = old.chars().take(26).collect();
                let name = (2..).map(|i| format!("{stem} ({i})")).find(|n| self.sheet_index(n).is_none()).unwrap();
                self.change((s + 1, 0, 0), |wb| {
                    let mut x = (*wb.sheets[s]).clone();
                    // Formulas that name their own sheet stay about the copy, as in Excel.
                    let new: Vec<_> = x.cells.iter().filter(|(_, c)| c.formula.is_some()).filter_map(|(k, c)| formula::fix(&c.input[1..], false, &old, Fix::Rename(&name)).map(|f| (*k, c.with_formula(&f)))).collect();
                    x.cells.extend(new);
                    for g in &mut x.sparks { g.fix(false, &old, Fix::Rename(&name)); }
                    x.name.clone_from(&name);
                    x.concealed = false;
                    let end = wb.sheets.len();
                    wb.sheets.insert(s + 1, Arc::new(x));
                    wb.ops.push(Op::AddSheet(name));
                    wb.ops.push(Op::Move(end, s + 1));
                    wb.rename_lists(s + 1);
                    wb.copy_pivots(s + 1);
                    wb.copy_slicers(s, s + 1);
                    Ok(())
                })?;
                Ok(Done { sheet: Some(s + 1), ..Done::default() })
            }
            Task::Page { page } => done(self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).page = Page { scale: page.scale.clamp(10, 400), margins: page.margins.map(|m| if m.is_finite() { m.clamp(0.0, 5.0) } else { 0.7 }), ..page }; Ok(()) })),
            Task::Protect { on, allow, password } => done(self.protect(s, on, allow, &password)),
            Task::ProtectBook { on, password } => done(self.protect_book(on, &password)),
            Task::Headings { on } => done(self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).no_heads = !on; Ok(()) })),
            Task::Gridlines { on } => done(self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).no_grid = !on; Ok(()) })),
            Task::MovePicture { index, r, c, dx, dy, w, h } => {
                if index >= self.sheets[s].pictures.len() || r >= MAX_ROWS || c >= MAX_COLS { return Err("That picture no longer exists.".into()); }
                done(self.restyle((s, r, c), |wb| { let p = &mut wb.sheet_mut(s).pictures[index]; (p.r, p.c, p.dx, p.dy, p.w, p.h) = (r, c, dx, dy, w.clamp(8, 4000), h.clamp(8, 4000)); Ok(()) }))
            }
            Task::SetShape { index, mut shape } => {
                let was = match index { Some(i) => Some(self.sheets[s].shapes.get(i).ok_or("That shape no longer exists.")?.from), None => None };
                if shape.r >= MAX_ROWS || shape.c >= MAX_COLS { return Err("The shape does not fit there.".into()); }
                let hex = |c: &String| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit());
                if ![Some(&shape.color), shape.fill.as_ref(), shape.line.as_ref()].into_iter().flatten().all(hex) { return Err("That colour is not valid.".into()); }
                (shape.w, shape.h, shape.rot) = (shape.w.min(4000), shape.h.min(4000), shape.rot.rem_euclid(360));
                (shape.weight, shape.size) = (shape.weight.clamp(0.25, 50.0), shape.size.clamp(1.0, 400.0));
                if !shape.is_line() { (shape.w, shape.h) = (shape.w.max(8), shape.h.max(8)); }
                shape.from = was.unwrap_or_default();
                done(self.restyle((s, shape.r, shape.c), |wb| { let l = &mut wb.sheet_mut(s).shapes; match index { Some(i) => l[i] = shape, None => l.push(shape) } Ok(()) }))
            }
            Task::DeleteShape { index } => {
                if index >= self.sheets[s].shapes.len() { return Err("That shape no longer exists.".into()); }
                done(self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).shapes.remove(index); Ok(()) }))
            }
            Task::DeletePicture { index } => {
                if index >= self.sheets[s].pictures.len() { return Err("That picture no longer exists.".into()); }
                done(self.restyle((s, 0, 0), |wb| { wb.sheet_mut(s).pictures.remove(index); Ok(()) }))
            }
            Task::Cond { index, cond } => done(self.set_cond(s, index, cond)),
            Task::DeleteCond { index } => done(self.delete_cond(s, index)),
            Task::MoveCond { index, up } => done(self.move_cond(s, index, up)),
            Task::ClearConds { rect } => done(self.clear_conds(s, rect)),
            Task::Check { rect, check } => done(self.set_check(s, rect, check)),
            Task::SetName { old, name, refers } => done(self.set_name(s, old.as_deref(), &name, &refers)),
            Task::DeleteName { name } => done(self.delete_name(&name)),
            Task::SortBy { rect, keys, headings } => self.sort_by(s, rect, &keys, headings).map(|a| Done { area: Some(a), ..Done::default() }),
            Task::Dedupe { rect, cols, headings } => self.dedupe(s, rect, &cols, headings).map(|(out, left)| Done { text: if out == 0 { "No duplicates found.".into() } else { format!("Removed {out} duplicate {}. {left} remain.", if out == 1 { "row" } else { "rows" }) }, ..Done::default() }),
            Task::Flash { r, c } => self.flash(s, r, c),
            Task::AdvancedFilter { rect, criteria, to, unique } => self.advanced_filter(s, rect, &criteria, to.as_deref(), unique),
            Task::Split { rect, by, merge, cuts } => self.split(s, rect, &by, merge, &cuts).map(|a| Done { area: Some(a), ..Done::default() }),
            Task::Table { rect, style, header } => self.table(s, rect, &style, header).map(|a| Done { area: Some(a), ..Done::default() }),
            Task::SetList { index, set } => done(self.set_list(s, index, set)),
            Task::Cells { rect, rows, delete } => self.slide_cells(s, rect, rows, delete).map(|a| Done { area: Some(a), ..Done::default() }),
            Task::FilterRule { col, op, a, b } => done(self.filter_rule(s, col, &op, &a, &b)),
            Task::Goal { r, c, value, by_r, by_c } => self.goal_seek((s, r, c), value, (s, by_r, by_c)).map(|v| Done { text: format!("Found: {} gives {}.", formula::cell_name(by_r, by_c), v), ..Done::default() }),
            Task::Pivot { source, to } => at(self.add_pivot(s, &source, to.as_deref())),
            Task::SetPivot { index, set } => done(self.set_pivot(s, index, &set)),
            Task::PivotField { index, field, set } => done(self.set_pivot_field(s, index, field, &set)),
            Task::Refresh { index } => self.refresh_pivots(index.map(|i| (s, i))).map(|l| Done { text: if l.is_empty() { String::new() } else { format!("Could not refresh {}.", l.join(", ")) }, ..Done::default() }),
            Task::PivotSource { index, source } => done(self.pivot_source(s, index, &source)),
            Task::PivotGroup { index, field, by } => done(self.group_pivot(s, index, field, &by)),
            Task::PivotMove { index, to } => at(self.move_pivot(s, index, &to)),
            Task::DeletePivot { index } => done(self.delete_pivot(s, index)),
            Task::PivotDetail { r, c } => at(self.pivot_detail(s, r, c)),
            Task::PivotSlicers { index, fields, x, y } => done(self.add_pivot_slicers(s, index, &fields, x, y)),
            Task::ConvertSummary => done(self.convert_summary(s)),
            Task::Slicers { list, cols, x, y } => done(self.add_slicers(s, list, &cols, x, y)),
            Task::SetSlicer { index, set } => done(self.set_slicer(s, index, &set)),
            Task::DeleteSlicer { index } => done(self.delete_slicer(s, index)),
            Task::Slice { index, pick, flip } => done(self.slice(s, index, pick, flip)),
            Task::ListRow { index } => self.list_row(s, index).map(|a| Done { area: Some(a), ..Done::default() }),
            Task::ListName { index, name } => done(self.list_rename(s, index, &name)),
            Task::ListTotals { index, on } => done(self.list_totals(s, index, on)),
            Task::ListSize { index, rect } => done(self.list_resize(s, index, rect)),
            Task::ListDrop { index } => done(self.list_drop(s, index)),
            Task::Clear { rect, what } => done(match what.as_str() {
                "contents" => self.clear(s, rect),
                "formats" => self.set_format(s, rect, &crate::workbook::FormatPatch { reset: true, ..Default::default() }),
                "notes" => self.restyle((s, rect.r0, rect.c0), |wb| { wb.sheet_mut(s).notes.retain(|k, _| !rect.contains(k.1, k.0)); Ok(()) }),
                "links" => self.restyle((s, rect.r0, rect.c0), |wb| { wb.sheet_mut(s).links.retain(|k, _| !rect.contains(k.1, k.0)); Ok(()) }),
                _ => self.change((s, rect.r0, rect.c0), |wb| {
                    wb.clear_pivots(s, rect);
                    let keys: Vec<Key> = wb.existing(s, rect).into_iter().filter(|k| !wb.filtered_out(s, k.1)).collect();
                    for k in keys { wb.put(k, None); }
                    let _ = wb.clear_sparks(s, &[rect], false);
                    let x = wb.sheet_mut(s);
                    x.notes.retain(|k, _| !rect.contains(k.1, k.0));
                    x.links.retain(|k, _| !rect.contains(k.1, k.0));
                    x.merges.retain(|m| !(rect.contains(m.r0, m.c0) && rect.contains(m.r1, m.c1)));
                    for c in &mut x.conds { c.cut(rect); }
                    x.conds.retain(|c| !c.areas.is_empty());
                    for c in &mut x.checks { c.areas = c.areas.iter().flat_map(|a| cut_out(*a, rect)).collect(); }
                    x.checks.retain(|c| !c.areas.is_empty());
                    Ok(())
                }),
            }),
        }
    }

    pub fn add_picture(&mut self, sheet: usize, r: u32, c: u32, name: &str, data: Vec<u8>, w: u32, h: u32) -> Result<(), String> {
        self.check_sheet(sheet)?;
        if data.len() > 30_000_000 { return Err("That picture is larger than 30 MB. Make it smaller first.".into()); }
        let ext = match data.get(..4) { Some([0x89, b'P', b'N', b'G']) => "png", Some([0xFF, 0xD8, ..]) => "jpg", Some([b'G', b'I', b'F', _]) => "gif", _ => return Err("Only PNG, JPEG and GIF pictures can be inserted.".into()) };
        let stem: String = name.rsplit_once('.').map_or(name, |x| x.0).chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').take(40).collect();
        let name = format!("{}{}.{ext}", if stem.trim().is_empty() { "picture" } else { stem.trim() }, self.state_id);
        self.restyle((sheet, r, c), |wb| { wb.sheet_mut(sheet).pictures.push(Picture { r, c, dx: 0, dy: 0, w: w.clamp(8, 4000), h: h.clamp(8, 4000), name, data: Arc::new(data), from: Default::default() }); Ok(()) })
    }
    pub fn picture(&self, sheet: usize, index: usize) -> Option<Arc<Vec<u8>>> { self.sheets.get(sheet)?.pictures.get(index).map(|p| p.data.clone()) }

    fn merge(&mut self, s: usize, rect: Rect, mode: &str) -> Result<(), String> {
        rect.check()?;
        if mode != "none" { self.practical(s, rect).check_size()?; }
        self.change((s, rect.r0, rect.c0), |wb| {
            wb.sheet_mut(s).merges.retain(|m| m.r1 < rect.r0 || m.r0 > rect.r1 || m.c1 < rect.c0 || m.c0 > rect.c1);
            if mode == "none" { return Ok(()); }
            let list: Vec<Rect> = if mode == "across" { let r = wb.practical(s, rect); (r.r0..=r.r1).map(|i| Rect { r0: i, r1: i, ..rect }).collect() } else { vec![rect] };
            for m in list {
                if m.rows() == 1 && m.cols() == 1 { continue; }
                // The first filled cell is kept; the others are cleared, as in Excel.
                let keys = wb.existing(s, m);
                let first = keys.iter().filter(|k| !wb.input(**k).is_empty()).min().copied();
                let home = (s, m.r0, m.c0);
                let mut keep = first.and_then(|k| wb.cell(k).map(|x| if k == home { x.clone() } else { moved(x, (k.1, k.2), (m.r0, m.c0)) })).or_else(|| wb.cell(home).cloned()).unwrap_or_default().typed();
                if mode == "center" { keep.fmt.align = Some(Align::Center); }
                for k in keys { let fmt = wb.format(k); wb.put(k, Some(Cell { fmt, ..Cell::default() }).filter(|c| !c.is_blank())); }
                wb.put(home, Some(keep).filter(|c| !c.is_blank()));
                wb.sheet_mut(s).merges.push(m);
            }
            Ok(())
        })
    }

    /// Moves everything besides cells when rows or columns are inserted or deleted.
    pub(crate) fn shift_extras(s: &mut Sheet, sh: &Shift) {
        let key = |&(c, r): &(u32, u32)| sh.cell(r, c).map(|(r, c)| (c, r));
        let areas = |l: &mut Vec<Rect>| *l = l.iter().flat_map(|a| crate::structure::shift_area(sh, *a)).collect();
        if !sh.whole() {} else if sh.rows { s.heights = s.heights.iter().filter_map(|(r, h)| sh.one(*r).map(|r| (r, *h))).collect(); s.page.breaks = s.page.breaks.iter().filter_map(|r| sh.one(*r)).collect(); }
        else { s.hidden_cols = s.hidden_cols.iter().filter_map(|c| sh.one(*c)).collect(); s.page.col_breaks = s.page.col_breaks.iter().filter_map(|c| sh.one(*c)).collect(); }
        areas(&mut s.merges);
        s.merges.retain(|m| m.rows() * m.cols() > 1);
        for c in &mut s.conds { areas(&mut c.areas); }
        s.conds.retain(|c| !c.areas.is_empty());
        for c in &mut s.checks { areas(&mut c.areas); }
        s.checks.retain(|c| !c.areas.is_empty());
        s.notes = s.notes.iter().filter_map(|(k, v)| key(k).map(|k| (k, v.clone()))).collect();
        s.links = s.links.iter().filter_map(|(k, v)| key(k).map(|k| (k, v.clone()))).collect();
        s.page.area = s.page.area.and_then(|a| shift_rect(sh, a));
        if sh.whole() { let t = if sh.rows { &mut s.page.title_rows } else { &mut s.page.title_cols }; *t = t.and_then(|(a, b)| sh.span(a, b)); }
        for g in &mut s.sparks { g.cells = g.cells.iter().filter_map(|(k, f)| key(k).map(|k| (k, f.clone()))).collect(); }
        s.sparks.retain(|g| !g.cells.is_empty());
        if sh.whole() { for (r, c) in s.pictures.iter_mut().map(|p| (&mut p.r, &mut p.c)).chain(s.shapes.iter_mut().map(|p| (&mut p.r, &mut p.c))) { let to = if sh.rows { r } else { c }; *to = sh.one(*to).unwrap_or(sh.at); } }
    }
    /// Updates the formulas inside rules, checks and names.
    pub(crate) fn fix_extras(&mut self, target: &str, how: Fix) {
        let fix = |f: &mut String, home: bool| if let Some(n) = formula::fix(f, home, target, how) { *f = n; };
        for i in 0..self.sheets.len() {
            if self.sheets[i].conds.is_empty() && self.sheets[i].checks.is_empty() && self.sheets[i].sparks.is_empty() { continue; }
            let home = self.sheets[i].name == target;
            let s = self.sheet_mut(i);
            for c in &mut s.conds { match &mut c.rule { Rule::Cell { a, b, .. } => { fix(a, home); fix(b, home); } Rule::Formula { f } => fix(f, home), Rule::Bars { at, .. } | Rule::Scale { at, .. } | Rule::Icons { at, .. } => at.iter_mut().for_each(|s| fix(&mut s.at, home)), _ => {} } }
            for raw in s.conds.iter_mut().filter_map(|c| c.raw.as_mut()) {
                let mut new = Raw::clone(raw);
                new.fix(&|f| formula::fix(f, home, target, how));
                if new != **raw { *raw = Arc::new(new); }
            }
            for g in &mut s.sparks { g.fix(home, target, how); }
            for c in &mut s.checks { fix(&mut c.a, home); fix(&mut c.b, home); }
        }
        for n in &mut self.names {
            if let Some(f) = formula::fix(&n.refers, false, target, how) { *n = Name::new(&n.name, &f, n.scope.clone(), n.hidden); }
            if let Fix::Rename(to) = how { if n.scope.as_deref() == Some(target) { n.scope = Some(to.into()); } }
        }
        if matches!(how, Fix::DropSheet) { self.names.retain(|n| n.scope.as_deref() != Some(target)); }
    }

    // ---- Lists ----

    /// Sorts rows by several columns, the first one deciding.
    pub fn sort_by(&mut self, s: usize, rect: Rect, keys: &[(u32, bool)], headings: bool) -> Result<Rect, String> {
        if keys.is_empty() { return Err("Choose a column to sort by.".into()); }
        let mut a = if rect.rows() == 1 && rect.cols() == 1 { self.region(s, rect.r0, rect.c0) } else { rect };
        if let Some(u) = self.sheets[s].used() { a.r1 = a.r1.min(u.r1); a.c1 = a.c1.min(u.c1).max(a.c0); }
        if headings { a.r0 += 1; }
        if a.r0 >= a.r1 { return Err("There is nothing to sort here. Select a cell in a list.".into()); }
        a.check_size()?;
        if self.sheets[s].merges.iter().any(|m| m.r0 <= a.r1 && m.r1 >= a.r0 && m.c0 <= a.c1 && m.c1 >= a.c0) { return Err("This list has merged cells. Unmerge them first, then sort.".into()); }
        let mut order: Vec<u32> = (a.r0..=a.r1).collect();
        order.sort_by(|x, y| keys.iter().map(|(c, up)| data::order(self.value((s, *x, *c)), self.value((s, *y, *c)), *up)).find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal));
        self.reorder(s, a, &order)?;
        Ok(a)
    }

    fn dedupe(&mut self, s: usize, rect: Rect, cols: &[u32], headings: bool) -> Result<(usize, usize), String> {
        if cols.is_empty() { return Err("Choose at least one column to compare.".into()); }
        let mut a = if rect.rows() == 1 && rect.cols() == 1 { self.region(s, rect.r0, rect.c0) } else { rect };
        if let Some(u) = self.sheets[s].used() { a.r1 = a.r1.min(u.r1).max(a.r0); a.c1 = a.c1.min(u.c1).max(a.c0); }
        if headings { a.r0 = (a.r0 + 1).min(a.r1); }
        a.check_size()?;
        let mut seen = std::collections::HashSet::new();
        let keep: Vec<u32> = (a.r0..=a.r1).filter(|r| seen.insert(cols.iter().map(|c| key(self.value((s, *r, *c)))).collect::<Vec<_>>())).collect();
        let out = a.rows() as usize - keep.len();
        if out == 0 { return Ok((0, keep.len())); }
        let mut edits = Vec::new();
        for (i, to) in (a.r0..=a.r1).enumerate() {
            for c in a.c0..=a.c1 {
                edits.push(((s, to, c), keep.get(i).and_then(|from| self.cell((s, *from, c)).map(|x| if *from == to { x.clone() } else { moved(x, (*from, c), (to, c)) }))));
            }
        }
        self.apply(edits)?;
        Ok((out, keep.len()))
    }

    /// Splits the texts of one column into the columns to its right.
    fn split(&mut self, s: usize, rect: Rect, by: &str, merge: bool, cuts: &[usize]) -> Result<Rect, String> {
        if rect.cols() != 1 { return Err("Select cells in one column only.".into()); }
        if by.is_empty() && cuts.is_empty() { return Err("Choose what separates the parts.".into()); }
        let a = self.practical(s, rect);
        a.check_size()?;
        let mut edits = Vec::new();
        let mut w = 1;
        for r in a.r0..=a.r1 {
            let k = (s, r, a.c0);
            let Some(x) = self.cell(k).filter(|x| x.formula.is_none() && !x.input.is_empty()) else { continue };
            let mut parts = vec![String::new()];
            let mut quoted = false;
            for (i, ch) in x.input.chars().enumerate() {
                if !cuts.is_empty() { if cuts.contains(&i) { parts.push(String::new()); } parts.last_mut().unwrap().push(ch); }
                else if ch == '"' { quoted = !quoted; } else if by.contains(ch) && !quoted { if !(merge && parts.last().is_some_and(String::is_empty)) { parts.push(String::new()); } } else { parts.last_mut().unwrap().push(ch); }
            }
            w = w.max(parts.len() as u32);
            for (i, p) in parts.iter().enumerate() { let k = (s, r, a.c0 + i as u32); if k.2 < MAX_COLS { edits.push((k, Some(Cell::from_input(p.trim(), Format { num: NumFmt::General, ..self.format(k) })))); } }
        }
        self.apply(edits)?;
        Ok(Rect { c1: (a.c0 + w - 1).min(MAX_COLS - 1), ..a })
    }

    fn advanced_filter(&mut self, s: usize, rect: Rect, criteria: &str, to: Option<&str>, unique: bool) -> Result<Done, String> {
        let mut a = if rect.rows() == 1 && rect.cols() == 1 { self.region(s, rect.r0, rect.c0) } else { rect };
        if let Some(u) = self.sheets[s].used() { a.r1 = a.r1.min(u.r1).max(a.r0); a.c1 = a.c1.min(u.c1).max(a.c0); }
        if a.r0 == a.r1 { return Err("Select a list with headings first.".into()); }
        a.check_size()?;
        let place = |t: &str| match formula::parse(t.trim().trim_start_matches('=')) { Ok(Expr::Area(x)) => x.sheet.as_ref().map_or(Some(s), |n| self.sheet_index(n)).map(|s| (s, x.rect())), _ => None }.ok_or_else(|| format!("“{t}” is not a range. Type something like A1:C10."));
        let mut rows: Vec<u32> = if criteria.trim().is_empty() { (a.r0 + 1..=a.r1).collect() } else {
            let (cs, mut c) = place(criteria)?;
            if let Some(u) = self.sheets[cs].used() { c.r1 = c.r1.min(u.r1.max(c.r0)); }
            if c.r0 == c.r1 { return Err("The criteria need the headings of the list, with the conditions below them.".into()); }
            self.criteria_rows(s, a, cs, c)
        };
        if unique { let mut seen = std::collections::HashSet::new(); rows.retain(|r| seen.insert((a.c0..=a.c1).map(|c| key(self.value((s, *r, c)))).collect::<Vec<_>>())); }
        let text = format!("{} of {} rows match.", rows.len(), a.r1 - a.r0);
        let Some(to) = to.filter(|t| !t.trim().is_empty()) else {
            let keep: BTreeSet<u32> = rows.into_iter().collect();
            self.change((s, a.r0, a.c0), |wb| { let h = &mut wb.sheet_mut(s).hidden; for r in a.r0 + 1..=a.r1 { if keep.contains(&r) { h.remove(&r); } else { h.insert(r); } } Ok(()) })?;
            return Ok(Done { text, area: Some(a), ..Done::default() });
        };
        let (ts, t) = place(to)?;
        rows.insert(0, a.r0);
        let dest = Rect { r0: t.r0, c0: t.c0, r1: t.r0 + rows.len() as u32 - 1, c1: t.c0 + a.cols() - 1 };
        dest.check().map_err(|_| "The rows do not fit there.".to_string())?;
        if ts == s && crate::lists::meets(dest, a) { return Err("Choose a place outside the list.".into()); }
        self.may_edit(ts, dest)?;
        // As in Excel, results are copied rather than formulas.
        let edits = rows.iter().enumerate().flat_map(|(i, r)| (a.c0..=a.c1).map(move |c| (i as u32, *r, c))).map(|(i, r, c)| ((ts, dest.r0 + i, dest.c0 + c - a.c0), self.cell((s, r, c)).map(|x| Cell { input: value::literal_input(&x.value, &x.fmt), value: x.value.clone(), fmt: x.fmt.clone(), ..Cell::default() }))).collect();
        self.apply(edits)?;
        Ok(Done { text, sheet: Some(ts), area: Some(dest) })
    }

    /// Colours a list as a table, turns the filter on, and can add a row of totals.
    fn table(&mut self, s: usize, rect: Rect, style: &str, header: bool) -> Result<Rect, String> {
        let mut a = if rect.rows() == 1 && rect.cols() == 1 { self.region(s, rect.r0, rect.c0) } else { rect };
        if let Some(u) = self.sheets[s].used() { a.r1 = a.r1.min(u.r1).max(a.r0); a.c1 = a.c1.min(u.c1).max(a.c0); }
        a.check_size()?;
        if self.sheets[s].lists.iter().any(|l| crate::lists::meets(l.rect, a)) { return Err("A table cannot lie over another one.".into()); }
        if self.sheets[s].merges.iter().any(|m| crate::lists::meets(*m, a)) { return Err("A table cannot hold merged cells. Unmerge them first.".into()); }
        self.as_one((s, a.r0, a.c0), |wb| {
            if !header { wb.slide_cells(s, Rect { r1: a.r0, ..a }, true, false)?; a.r1 += 1; }
            wb.change((s, a.r0, a.c0), |wb| {
                // A table needs one row under its headings.
                if a.r1 == a.r0 { if wb.existing(s, Rect { r0: a.r0 + 1, r1: a.r0 + 1, ..a }).iter().any(|k| !wb.input(*k).is_empty()) { wb.shift(s, formula::Shift { rows: true, at: a.r0 + 1, n: 1, delete: false, band: formula::ALL }); } a.r1 += 1; }
                let x = wb.sheet_mut(s);
                if x.filter.as_ref().is_some_and(|f| crate::lists::meets(f.rect, a)) { let f = x.filter.take().unwrap(); x.hidden.retain(|r| *r < f.rect.r0 || *r > f.rect.r1); }
                if x.filter.is_none() { x.filter = Some(crate::structure::Filter { rect: a, excluded: BTreeMap::new() }); }
                wb.add_list(s, a, false);
                let l = wb.sheet_mut(s).lists.last_mut().unwrap();
                (l.style, l.buttons) = (style.into(), true);
                Ok(())
            })
        })?;
        Ok(a)
    }
    /// Writes a total under each column of numbers.
    pub(crate) fn total_row(&mut self, s: usize, a: Rect, color: Option<&str>, header: bool) {
        let (wb, r) = (self, a.r1 + 1);
        let line = |c: &str| crate::value::Line { style: Default::default(), color: Some(c.into()) };
                let first = a.r0 + u32::from(header);
                let sums: Vec<bool> = (a.c0..=a.c1).map(|c| { let v = wb.value((s, a.r1, c)); matches!(v, Value::Num(_)) && !wb.format((s, a.r1, c)).is_date() }).collect();
                for (i, c) in (a.c0..=a.c1).enumerate() {
                    let n = formula::col_name(c);
                    let text = if sums[i] { format!("=SUBTOTAL(109,{n}{}:{n}{})", first + 1, a.r1 + 1) } else if i == 0 { "Total".into() } else { String::new() };
                    let mut x = Cell::from_input(&text, wb.format((s, a.r1, c)));
                    if let Some(color) = color {
                    x.fmt.bold = true;
                    x.fmt.fill = None;
                    x.fmt.borders = 5;
                    x.fmt.lines = Some(Box::new([crate::value::Line { style: crate::value::LineStyle::Medium, color: Some(color.into()) }, line(color), line(color), line(color)])); }
                    wb.put((s, r, c), Some(x));
                }
    }

    /// Keeps the rows whose value in a filtered column meets a condition.
    fn filter_rule(&mut self, s: usize, col: u32, op: &str, a: &str, b: &str) -> Result<(), String> {
        let Some(f) = self.sheets[s].filter.as_ref() else { return Err("The filter is no longer on.".into()) };
        let (r0, r1) = (f.rect.r0 + 1, self.list_end(s, f.rect));
        let parse = |t: &str| Cell::from_input(t, Format::default()).value;
        let (x, y) = (parse(a), parse(b));
        let mut nums: Vec<f64> = (r0..=r1).filter_map(|r| match self.value((s, r, col)) { Value::Num(n) => Some(*n), _ => None }).collect();
        nums.sort_by(f64::total_cmp);
        let average = nums.iter().sum::<f64>() / nums.len().max(1) as f64;
        let k = (a.parse::<usize>().unwrap_or(10)).clamp(1, nums.len().max(1));
        let limit = if nums.is_empty() { 0.0 } else if op == "top" { nums[nums.len() - k] } else { nums[k - 1] };
        let keeps = |v: &Value, t: &str| {
            let (t, q) = (t.to_lowercase(), a.to_lowercase());
            let same = std::mem::discriminant(v) == std::mem::discriminant(&x);
            match op {
                "contains" => wildcard(&format!("*{q}*"), &t), "notcontains" => !wildcard(&format!("*{q}*"), &t), "begins" => wildcard(&format!("{q}*"), &t), "ends" => wildcard(&format!("*{q}"), &t),
                "eq" => compare(v, &x).is_eq() || wildcard(&q, &t), "ne" => !(compare(v, &x).is_eq() || wildcard(&q, &t)),
                "between" => same && compare(v, &x).is_ge() && compare(v, &y).is_le(),
                "above" => matches!(v, Value::Num(n) if *n > average), "below" => matches!(v, Value::Num(n) if *n < average),
                "top" => matches!(v, Value::Num(n) if *n >= limit), "bottom" => matches!(v, Value::Num(n) if *n <= limit),
                op => same && cmp(op).is_some_and(|o| meets(o, v, &x)),
            }
        };
        let (mut out, mut stay) = (BTreeSet::new(), BTreeSet::new());
        for r in r0..=r1 { let t = self.display((s, r, col)); if keeps(self.value((s, r, col)), &t) { stay.insert(t); } else { out.insert(t); } }
        self.set_filter(s, col, out.difference(&stay).cloned().collect())
    }

    /// Changes the number in `by` until the formula in `at` gives `goal`.
    fn goal_seek(&mut self, at: Key, goal: f64, by: Key) -> Result<String, String> {
        if self.cell(at).is_none_or(|x| x.formula.is_none()) { return Err("The cell to set needs a formula.".into()); }
        let start = match self.cell(by) { None => 0.0, Some(Cell { formula: None, value: Value::Num(n), .. }) => *n, Some(Cell { formula: None, value: Value::Empty, .. }) => 0.0, _ => return Err("The cell to change needs a plain number.".into()) };
        let old = self.cell(by).cloned();
        let mut f = |x: f64| -> Option<f64> {
            let mut c = old.clone().unwrap_or_default();
            c.value = Value::Num(x);
            self.sheet_mut(by.0).cells.insert((by.2, by.1), c);
            self.recalc_cells(&[by]);
            match self.value(at) { Value::Num(n) => Some(n - goal), _ => None }
        };
        let close = 1e-9 * goal.abs().max(1.0);
        let mut found = None;
        let (mut x0, mut y0) = (start, f(start));
        let mut x1 = if start == 0.0 { 1.0 } else { start * 1.01 };
        for _ in 0..100 {
            let y1 = f(x1);
            let (Some(a), Some(b)) = (y0, y1) else { break };
            if b.abs() <= close { found = Some(x1); break; }
            if a == b { x1 += x1.abs().max(1.0); continue; }
            let next = x1 - b * (x1 - x0) / (b - a);
            if !next.is_finite() { break; }
            (x0, y0, x1) = (x1, y1, next);
        }
        // Whatever happened, the cell first goes back; a result is then one undoable change.
        self.sheet_mut(by.0).cells.remove(&(by.2, by.1));
        if let Some(c) = old { self.sheet_mut(by.0).cells.insert((by.2, by.1), c); }
        self.recalc_cells(&[by]);
        let Some(x) = found else { return Err("No value was found that gives this result. Check that the formula depends on the cell to change.".into()) };
        let x: f64 = format!("{x:.10e}").parse().unwrap_or(x);
        self.set(by, &value::full_number(x))?;
        Ok(self.display(at))
    }

}

#[derive(Serialize, Default, Debug)]
pub struct Done { pub text: String, pub sheet: Option<usize>, pub area: Option<Rect> }

/// What the interface needs to know about the active cell.
#[derive(Serialize)]
pub struct CellInfo { pub note: Option<String>, pub link: Option<String>, pub list: bool, pub check: Option<Check>, pub array: Option<Rect>, pub spilled: Option<(u32, u32)>, pub explain: Option<&'static str>, pub merge: Option<Rect>, /** The group of the sparkline here, the cells it draws and those of the whole group. */ pub spark: Option<(usize, String, String)>, pub hint: Option<(String, String)> }
impl Workbook {
    pub fn cell_info(&self, k: Key) -> CellInfo {
        let (s, r, c) = k;
        let sheet = &self.sheets[s];
        let x = self.cell(k);
        let check = self.check_at(k).cloned();
        CellInfo {
            note: sheet.notes.get(&(c, r)).cloned(), link: sheet.links.get(&(c, r)).cloned(),
            list: check.as_ref().is_some_and(|c| c.kind == "list" && c.dropdown),
            hint: check.as_ref().filter(|c| !c.hint.is_empty()).map(|c| (c.hint_title.clone(), c.hint.clone())), check,
            spark: self.spark_at(s, r, c).map(|(i, f)| { let all = self.spark_block(s, i).unwrap_or_else(|| f.clone()); (i, f, all) }), array: self.spill_of(k), spilled: x.and_then(|x| x.spilled).map(|(c, r)| (r, c)),
            explain: x.and_then(|x| match x.value { Value::Err(e) => Some(explain(e)), _ => None }),
            merge: sheet.merges.iter().find(|m| m.contains(r, c)).copied(),
        }
    }
    /// The longest texts of each column with their formats, to work out how wide it has to be.
    pub fn longest(&self, sheet: usize, rect: Rect, rows: bool) -> Vec<CellView> {
        let mut best: BTreeMap<u32, Vec<(usize, u32, u32)>> = BTreeMap::new();
        let Some(s) = self.sheets.get(sheet) else { return vec![] };
        s.each(rect, &mut |r, c, x| {
            if x.value == Value::Empty || s.merges.iter().any(|m| m.contains(r, c) && m.cols() > 1) { return; }
            let len = match &x.value { Value::Text(t) => t.len(), v => value::display(v, &x.fmt).len() } * x.fmt.size.unwrap_or(110) as usize;
            let l = best.entry(if rows { r } else { c }).or_default();
            l.push((len, r, c));
            if l.len() > 40 { l.sort_by(|a, b| b.cmp(a)); l.truncate(12); }
        });
        best.into_values().flat_map(|mut l| { l.sort_by(|a, b| b.cmp(a)); l.truncate(12); l }).flat_map(|(_, r, c)| self.view(sheet, Rect { r0: r, c0: c, r1: r, c1: c })).collect()
    }
}
pub fn explain(e: ErrorKind) -> &'static str {
    match e {
        ErrorKind::Div0 => "The formula divides by zero or by an empty cell. Check the cell it divides by, or use IFERROR to show something else.",
        ErrorKind::Value => "The formula expects a number but found text, or found several cells where it needs one. Check the cells it uses.",
        ErrorKind::Ref => "The formula points to cells that no longer exist, usually because a row, column or sheet was deleted. Undo that, or pick the cells again.",
        ErrorKind::Name => "The formula has a name that is not known here. Check the spelling of the function, and put text between quotation marks.",
        ErrorKind::NA => "The value looked for was not found. Check the spelling and spaces, or use IFNA to show something else.",
        ErrorKind::Num => "The result is too large, or a number is outside what the function accepts, such as the square root of a negative number.",
        ErrorKind::Circular => "The formula depends on its own cell, directly or through other cells. Point it to other cells.",
        ErrorKind::Null => "The two areas in the formula have no cells in common. Separate them with a comma or a colon.",
        ErrorKind::Spill => "The formula gives a list, but the cells it needs are not empty. Clear the cells below and to the right of it.",
        ErrorKind::Calc => "The formula gives an empty list. With FILTER, add a third part to show when nothing matches.",
    }
}

// ---- Templates ----

/// A workbook described in short form, as the templates of the File page are.
#[derive(Deserialize)]
pub struct Plan { pub sheets: Vec<PlanSheet>, #[serde(default)] pub names: Vec<(String, String)> }
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct PlanSheet {
    pub name: String,
    /// Where each block of rows starts, the look of its columns, and the rows.
    pub blocks: Vec<Block>,
    /// Formats put on areas after the cells, in order.
    pub looks: Vec<(Rect, crate::workbook::FormatPatch)>,
    pub widths: Vec<f64>, pub heights: BTreeMap<u32, f64>, pub freeze: (u32, u32), pub no_grid: bool,
    pub tab: Option<String>, pub tasks: Vec<Task>, pub charts: Vec<crate::structure::Chart>,
}
#[derive(Deserialize)]
pub struct Block { pub at: (u32, u32), pub rows: Vec<Vec<String>> }

impl Workbook {
    pub fn from_plan(p: Plan) -> Result<Workbook, String> {
        let mut wb = Workbook::with_sheets(p.sheets.iter().map(|s| Sheet::new(&s.name)).collect());
        // One undoable change per step would be slow and pointless: the history is dropped at the end.
        for (i, s) in p.sheets.into_iter().enumerate() {
            let mut edits = Vec::new();
            for b in s.blocks { for (r, row) in b.rows.into_iter().enumerate() { for (c, text) in row.into_iter().enumerate() { if !text.is_empty() { edits.push(((i, b.at.0 + r as u32, b.at.1 + c as u32), text)); } } } }
            let cells = edits.into_iter().map(|(k, t)| (k, Some(Cell::from_input(&t, Format::default())))).collect();
            wb.apply(cells)?;
            for (rect, look) in s.looks { wb.set_format(i, rect, &look)?; }
            let x = wb.sheet_mut(i);
            x.widths = s.widths.iter().enumerate().map(|(c, w)| (c as u32, *w)).collect();
            (x.heights, x.freeze, x.no_grid, x.tab) = (s.heights, s.freeze, s.no_grid, s.tab);
            for t in s.tasks { wb.task(i, t)?; }
            for c in s.charts { wb.set_chart(i, None, c)?; }
        }
        for (n, r) in p.names { wb.set_name(0, None, &n, &r)?; }
        wb.forget_history();
        Ok(wb)
    }

    /// The numbers that AutoSum would add up for a cell: those above it, or else those to its left.
    pub fn sum_area(&self, s: usize, r: u32, c: u32) -> Option<Rect> {
        let num = |r: u32, c: u32| matches!(self.value((s, r, c)), Value::Num(_)) ;
        let run = |n: u32, at: &dyn Fn(u32) -> (u32, u32)| {
            // One empty cell in between is skipped, as Excel does.
            let mut end = n;
            while end > 0 && n - end < 2 && !{ let (r, c) = at(end - 1); num(r, c) } { end -= 1; }
            let mut start = end;
            while start > 0 && { let (r, c) = at(start - 1); num(r, c) } { start -= 1; }
            (start < end).then(|| (start, end - 1))
        };
        if let Some((a, _)) = run(r, &|i| (i, c)) { return Some(Rect { r0: a, r1: r - 1, c0: c, c1: c }); }
        run(c, &|i| (r, i)).map(|(a, _)| Rect { r0: r, r1: r, c0: a, c1: c - 1 })
    }

    /// Enters the same text in every selected cell; formulas adjust to each.
    pub fn set_all(&mut self, s: usize, rect: Rect, home: (u32, u32), input: &str) -> Result<(), String> {
        self.check_sheet(s)?;
        let rect = self.practical(s, rect);
        rect.check_size()?;
        if let Some(f) = input.strip_prefix('=') { formula::parse(f)?; }
        let edits = rect.keys(s).filter(|k| !self.filtered_out(s, k.1)).map(|k| { let c = Cell::from_input(input, self.format(k)); (k, Some(if c.formula.is_some() { moved(&c, home, (k.1, k.2)) } else { c })) }).collect();
        self.apply(edits)?;
        Ok(())
    }
    pub fn sheet_tabs(&self) -> Vec<Tab> { self.sheets.iter().map(|s| Tab { name: s.name.clone(), color: s.tab.clone(), hidden: s.concealed, protected: s.protected }).collect() }
    pub fn is_protected(&self, s: usize) -> bool { self.sheets.get(s).is_some_and(|s| s.protected) }
}
#[derive(Serialize)]
pub struct Tab { pub name: String, pub color: Option<String>, pub hidden: bool, pub protected: bool }
