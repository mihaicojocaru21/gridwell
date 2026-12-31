//! The worksheet functions.
use crate::eval::{compare, finite, holds, power, round_to, to_bool, to_num, to_text, wildcard, Criterion, Ctx, Grid, Val, R};
use crate::formula::{self, col_name, Expr, Op};
use crate::numfmt;
use crate::value::{date_to_serial, parse_number, serial_to_date, ErrorKind, Value};
use crate::workbook::{Hasher, Rect, MAX_COLS, MAX_ROWS};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::OnceLock;
use ErrorKind::{Calc, Div0, Num as NumErr, Ref, Value as Bad, NA};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Plain, Lazy }
/// How many arguments a function takes, and which of them are single values ("s") rather than cells ("a").
/// The last letter counts for all arguments after it.
pub struct Spec { pub min: usize, pub max: usize, pub kind: Kind, args: &'static str }
impl Spec { pub fn single(&self, i: usize) -> bool { let b = self.args.as_bytes(); b.get(i).or(b.last()) == Some(&b's') } }

const ANY: usize = 255;
const TABLE: &[(&str, usize, usize, &str)] = &[
    ("IF", 2, 3, "lazy"), ("IFS", 2, ANY, "lazy"), ("IFERROR", 2, 2, "lazy"), ("IFNA", 2, 2, "lazy"), ("SWITCH", 3, ANY, "lazy"), ("CHOOSE", 2, ANY, "lazy"), ("LET", 3, ANY, "lazy"), ("ISFORMULA", 1, 1, "lazy"), ("FORMULATEXT", 1, 1, "lazy"),
    ("AND", 1, ANY, "a"), ("OR", 1, ANY, "a"), ("XOR", 1, ANY, "a"), ("NOT", 1, 1, "s"), ("TRUE", 0, 0, ""), ("FALSE", 0, 0, ""), ("NA", 0, 0, ""),
    ("ISBLANK", 1, 1, "v"), ("ISNUMBER", 1, 1, "v"), ("ISTEXT", 1, 1, "v"), ("ISNONTEXT", 1, 1, "v"), ("ISLOGICAL", 1, 1, "v"), ("ISERROR", 1, 1, "v"), ("ISERR", 1, 1, "v"), ("ISNA", 1, 1, "v"), ("ERROR.TYPE", 1, 1, "v"), ("ISREF", 1, 1, "a"), ("TYPE", 1, 1, "a"), ("N", 1, 1, "s"), ("T", 1, 1, "s"), ("ISEVEN", 1, 1, "s"), ("ISODD", 1, 1, "s"),
    ("SUM", 1, ANY, "a"), ("PRODUCT", 1, ANY, "a"), ("AVERAGE", 1, ANY, "a"), ("AVERAGEA", 1, ANY, "a"), ("MIN", 1, ANY, "a"), ("MAX", 1, ANY, "a"), ("COUNT", 1, ANY, "a"), ("COUNTA", 1, ANY, "a"), ("COUNTBLANK", 1, 1, "a"), ("SUMSQ", 1, ANY, "a"),
    ("SUMIF", 2, 3, "asa"), ("AVERAGEIF", 2, 3, "asa"), ("COUNTIF", 2, 2, "as"), ("SUMIFS", 3, ANY, "ifs"), ("AVERAGEIFS", 3, ANY, "ifs"), ("MINIFS", 3, ANY, "ifs"), ("MAXIFS", 3, ANY, "ifs"), ("COUNTIFS", 2, ANY, "a"), ("SUMPRODUCT", 1, ANY, "a"), ("SUBTOTAL", 2, ANY, "sa"), ("AGGREGATE", 3, ANY, "ssa"),
    ("MEDIAN", 1, ANY, "a"), ("MODE", 1, ANY, "a"), ("MODE.SNGL", 1, ANY, "a"), ("STDEV", 1, ANY, "a"), ("STDEV.S", 1, ANY, "a"), ("STDEV.P", 1, ANY, "a"), ("STDEVP", 1, ANY, "a"), ("VAR", 1, ANY, "a"), ("VAR.S", 1, ANY, "a"), ("VAR.P", 1, ANY, "a"), ("VARP", 1, ANY, "a"), ("GEOMEAN", 1, ANY, "a"), ("HARMEAN", 1, ANY, "a"), ("AVEDEV", 1, ANY, "a"), ("DEVSQ", 1, ANY, "a"), ("SKEW", 1, ANY, "a"), ("KURT", 1, ANY, "a"),
    ("LARGE", 2, 2, "as"), ("SMALL", 2, 2, "as"), ("RANK", 2, 3, "sas"), ("RANK.EQ", 2, 3, "sas"), ("RANK.AVG", 2, 3, "sas"), ("PERCENTILE", 2, 2, "as"), ("PERCENTILE.INC", 2, 2, "as"), ("PERCENTILE.EXC", 2, 2, "as"), ("QUARTILE", 2, 2, "as"), ("QUARTILE.INC", 2, 2, "as"), ("QUARTILE.EXC", 2, 2, "as"), ("PERCENTRANK", 2, 3, "as"), ("PERCENTRANK.INC", 2, 3, "as"), ("TRIMMEAN", 2, 2, "as"),
    ("CORREL", 2, 2, "a"), ("PEARSON", 2, 2, "a"), ("RSQ", 2, 2, "a"), ("SLOPE", 2, 2, "a"), ("INTERCEPT", 2, 2, "a"), ("COVAR", 2, 2, "a"), ("COVARIANCE.P", 2, 2, "a"), ("COVARIANCE.S", 2, 2, "a"), ("FORECAST", 3, 3, "saa"), ("FORECAST.LINEAR", 3, 3, "saa"), ("FREQUENCY", 2, 2, "a"),
    ("NORM.DIST", 4, 4, "s"), ("NORMDIST", 4, 4, "s"), ("NORM.S.DIST", 2, 2, "s"), ("NORMSDIST", 1, 1, "s"), ("NORM.INV", 3, 3, "s"), ("NORMINV", 3, 3, "s"), ("NORM.S.INV", 1, 1, "s"), ("NORMSINV", 1, 1, "s"), ("STANDARDIZE", 3, 3, "s"),
    ("ROUND", 1, 2, "s"), ("ROUNDUP", 1, 2, "s"), ("ROUNDDOWN", 1, 2, "s"), ("TRUNC", 1, 2, "s"), ("INT", 1, 1, "s"), ("ABS", 1, 1, "s"), ("SIGN", 1, 1, "s"), ("SQRT", 1, 1, "s"), ("SQRTPI", 1, 1, "s"), ("POWER", 2, 2, "s"), ("EXP", 1, 1, "s"), ("LN", 1, 1, "s"), ("LOG10", 1, 1, "s"), ("LOG", 1, 2, "s"), ("MOD", 2, 2, "s"), ("QUOTIENT", 2, 2, "s"), ("PI", 0, 0, ""),
    ("CEILING", 2, 2, "s"), ("FLOOR", 2, 2, "s"), ("CEILING.MATH", 1, 3, "s"), ("FLOOR.MATH", 1, 3, "s"), ("MROUND", 2, 2, "s"), ("EVEN", 1, 1, "s"), ("ODD", 1, 1, "s"), ("GCD", 1, ANY, "a"), ("LCM", 1, ANY, "a"), ("FACT", 1, 1, "s"), ("COMBIN", 2, 2, "s"), ("PERMUT", 2, 2, "s"), ("RAND", 0, 0, ""), ("RANDBETWEEN", 2, 2, "s"), ("RANDARRAY", 0, 5, "s"),
    ("SIN", 1, 1, "s"), ("COS", 1, 1, "s"), ("TAN", 1, 1, "s"), ("ASIN", 1, 1, "s"), ("ACOS", 1, 1, "s"), ("ATAN", 1, 1, "s"), ("ATAN2", 2, 2, "s"), ("SINH", 1, 1, "s"), ("COSH", 1, 1, "s"), ("TANH", 1, 1, "s"), ("DEGREES", 1, 1, "s"), ("RADIANS", 1, 1, "s"), ("ROMAN", 1, 2, "s"), ("ARABIC", 1, 1, "s"), ("BASE", 2, 3, "s"), ("DECIMAL", 2, 2, "s"), ("MMULT", 2, 2, "a"),
    ("LEN", 1, 1, "s"), ("UPPER", 1, 1, "s"), ("LOWER", 1, 1, "s"), ("PROPER", 1, 1, "s"), ("TRIM", 1, 1, "s"), ("CLEAN", 1, 1, "s"), ("LEFT", 1, 2, "s"), ("RIGHT", 1, 2, "s"), ("MID", 3, 3, "s"), ("CONCAT", 1, ANY, "a"), ("CONCATENATE", 1, ANY, "s"), ("TEXTJOIN", 3, ANY, "ssa"), ("TEXT", 2, 2, "s"), ("VALUE", 1, 1, "s"), ("NUMBERVALUE", 1, 3, "s"), ("SUBSTITUTE", 3, 4, "s"), ("REPLACE", 4, 4, "s"), ("FIND", 2, 3, "s"), ("SEARCH", 2, 3, "s"), ("REPT", 2, 2, "s"), ("CHAR", 1, 1, "s"), ("CODE", 1, 1, "s"), ("UNICHAR", 1, 1, "s"), ("UNICODE", 1, 1, "s"), ("EXACT", 2, 2, "s"), ("FIXED", 1, 3, "s"), ("DOLLAR", 1, 2, "s"),
    ("TODAY", 0, 0, ""), ("NOW", 0, 0, ""), ("DATE", 3, 3, "s"), ("TIME", 3, 3, "s"), ("DATEVALUE", 1, 1, "s"), ("TIMEVALUE", 1, 1, "s"), ("YEAR", 1, 1, "s"), ("MONTH", 1, 1, "s"), ("DAY", 1, 1, "s"), ("HOUR", 1, 1, "s"), ("MINUTE", 1, 1, "s"), ("SECOND", 1, 1, "s"), ("WEEKDAY", 1, 2, "s"), ("WEEKNUM", 1, 2, "s"), ("ISOWEEKNUM", 1, 1, "s"), ("EDATE", 2, 2, "s"), ("EOMONTH", 2, 2, "s"), ("DAYS", 2, 2, "s"), ("DAYS360", 2, 3, "s"), ("NETWORKDAYS", 2, 3, "ssa"), ("WORKDAY", 2, 3, "ssa"), ("DATEDIF", 3, 3, "s"), ("YEARFRAC", 2, 3, "s"),
    ("INDEX", 2, 3, "ass"), ("MATCH", 2, 3, "sas"), ("XMATCH", 2, 4, "sas"), ("VLOOKUP", 3, 4, "sass"), ("HLOOKUP", 3, 4, "sass"), ("XLOOKUP", 3, 6, "saaass"), ("LOOKUP", 2, 3, "saa"), ("OFFSET", 3, 5, "as"), ("INDIRECT", 1, 2, "s"), ("ROW", 0, 1, "a"), ("COLUMN", 0, 1, "a"), ("ROWS", 1, 1, "a"), ("COLUMNS", 1, 1, "a"), ("ADDRESS", 2, 5, "s"), ("SHEET", 0, 0, ""), ("SHEETS", 0, 0, ""), ("HYPERLINK", 1, 2, "s"),
    ("TRANSPOSE", 1, 1, "a"), ("FILTER", 2, 3, "a"), ("SORT", 1, 4, "a"), ("SORTBY", 2, ANY, "a"), ("UNIQUE", 1, 3, "ass"), ("SEQUENCE", 1, 4, "s"), ("TAKE", 2, 3, "ass"), ("DROP", 2, 3, "ass"), ("VSTACK", 1, ANY, "a"), ("HSTACK", 1, ANY, "a"), ("CHOOSECOLS", 2, ANY, "a"), ("CHOOSEROWS", 2, ANY, "a"), ("TOCOL", 1, 2, "as"), ("TOROW", 1, 2, "as"),
    ("PMT", 3, 5, "s"), ("PV", 3, 5, "s"), ("FV", 3, 5, "s"), ("NPER", 3, 5, "s"), ("RATE", 3, 6, "s"), ("IPMT", 4, 6, "s"), ("PPMT", 4, 6, "s"), ("CUMIPMT", 6, 6, "s"), ("CUMPRINC", 6, 6, "s"), ("NPV", 2, ANY, "sa"), ("IRR", 1, 2, "as"), ("MIRR", 3, 3, "ass"), ("XNPV", 3, 3, "saa"), ("XIRR", 2, 3, "aas"), ("SLN", 3, 3, "s"), ("SYD", 4, 4, "s"), ("DDB", 4, 5, "s"), ("EFFECT", 2, 2, "s"), ("NOMINAL", 2, 2, "s"),
];
pub fn spec(name: &str) -> Option<&'static Spec> {
    static MAP: OnceLock<HashMap<&'static str, Spec, Hasher>> = OnceLock::new();
    MAP.get_or_init(|| TABLE.iter().chain(crate::more::MORE).map(|&(n, min, max, args)| (n, Spec { min, max, kind: if args == "lazy" { Kind::Lazy } else { Kind::Plain }, args: match args { "v" => "s", "ifs" => "a", a => a } })).collect()).get(name)
}
/// Functions whose result can change without any cell changing.
pub fn volatile(name: &str) -> bool { matches!(name, "NOW" | "TODAY" | "RAND" | "RANDBETWEEN" | "RANDARRAY" | "OFFSET" | "INDIRECT") }
pub fn dynamic(name: &str) -> bool { matches!(name, "OFFSET" | "INDIRECT") }

fn n(x: f64) -> R<Val> { finite(x).map(Val::One) }
fn b(x: bool) -> R<Val> { Ok(Val::One(Value::Bool(x))) }
fn t(s: impl Into<String>) -> R<Val> { let s = s.into(); if s.len() > 200_000 { Err(Bad) } else { Ok(Val::One(Value::Text(s))) } }
fn count(x: f64) -> R<usize> { if x < 0.0 { Err(Bad) } else { Ok(x.min(1e9) as usize) } }
fn mean(v: &[f64]) -> R<f64> { if v.is_empty() { Err(Div0) } else { Ok(v.iter().sum::<f64>() / v.len() as f64) } }
fn devsq(v: &[f64]) -> R<f64> { let m = mean(v)?; Ok(v.iter().map(|x| (x - m).powi(2)).sum()) }
fn sorted(mut v: Vec<f64>) -> Vec<f64> { v.sort_by(f64::total_cmp); v }
fn day(x: f64) -> R<(i64, i64, i64)> { serial_to_date(x).ok_or(NumErr) }
fn month_end(y: i64, m: i64) -> i64 { (date_to_serial(y, m + 1, 1) - date_to_serial(y, m, 1)) as i64 }
fn months_on(d: f64, by: f64) -> R<f64> {
    let (y, m, d) = day(d)?;
    if by.abs() > 120_000.0 { return Err(NumErr); }
    let k = m + by.trunc() as i64;
    let s = date_to_serial(y, k, d.min(month_end(y, k)));
    serial_to_date(s).map(|_| s).ok_or(NumErr)
}
fn iso_week(d: f64) -> f64 {
    let thursday = d.floor() - (d.floor() - 2.0).rem_euclid(7.0) + 3.0;
    let y = serial_to_date(thursday).map_or(1900, |x| x.0);
    ((thursday - date_to_serial(y, 1, 1)) / 7.0).floor() + 1.0
}
/// The share of a normal curve below z.
fn phi(z: f64) -> f64 {
    // Numerical Recipes' erfc, good to about 1e-7 relative, refined by one series step near zero.
    if z.abs() < 3.0 { let (mut term, mut sum, mut k) = (z, z, 1.0); while term.abs() > 1e-17 && k < 200.0 { term *= z * z / (2.0 * k + 1.0); sum += term; k += 1.0; } return 0.5 + sum * (-z * z / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt(); }
    let x = z.abs(); let (mut f, mut k) = (0.0, 60.0); while k > 0.0 { f = k / (x + f); k -= 1.0; }
    let tail = (-x * x / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt() / (x + f);
    if z > 0.0 { 1.0 - tail } else { tail }
}
fn phi_inv(p: f64) -> R<f64> {
    if !(p > 0.0 && p < 1.0) { return Err(NumErr); }
    let (mut lo, mut hi) = (-40.0, 40.0);
    for _ in 0..200 { let m = (lo + hi) / 2.0; if phi(m) < p { lo = m } else { hi = m } }
    Ok((lo + hi) / 2.0)
}
fn percentile(v: &[f64], p: f64, exclusive: bool) -> R<f64> {
    if v.is_empty() || !(0.0..=1.0).contains(&p) { return Err(NumErr); }
    let k = if exclusive { p * (v.len() as f64 + 1.0) - 1.0 } else { p * (v.len() as f64 - 1.0) };
    if k < 0.0 || k > v.len() as f64 - 1.0 { return Err(NumErr); }
    let i = k.floor() as usize;
    Ok(v[i] + (k - i as f64) * (v.get(i + 1).unwrap_or(&v[i]) - v[i]))
}
// Money: `kind` is 1 when payments come at the start of each period.
fn fv(rate: f64, nper: f64, pmt: f64, pv: f64, kind: f64) -> f64 {
    if rate == 0.0 { return -(pv + pmt * nper); }
    let g = (1.0 + rate).powf(nper);
    -(pv * g + pmt * (1.0 + rate * kind) * (g - 1.0) / rate)
}
fn pmt(rate: f64, nper: f64, pv: f64, fv: f64, kind: f64) -> R<f64> {
    if nper == 0.0 { return Err(NumErr); }
    if rate == 0.0 { return Ok(-(pv + fv) / nper); }
    let g = (1.0 + rate).powf(nper);
    Ok(-rate * (pv * g + fv) / ((1.0 + rate * kind) * (g - 1.0)))
}
fn ipmt(rate: f64, per: f64, nper: f64, pv: f64, future: f64, kind: f64) -> R<f64> {
    if per < 1.0 || per > nper { return Err(NumErr); }
    let p = pmt(rate, nper, pv, future, kind)?;
    let i = fv(rate, per - 1.0, p, pv, kind) * rate;
    Ok(if kind == 1.0 { if per == 1.0 { 0.0 } else { (fv(rate, per - 2.0, p, pv, 1.0) - p) * rate } } else { i })
}
/// Finds where `f` is zero, starting near `guess`.
fn solve(guess: f64, f: impl Fn(f64) -> f64) -> R<f64> {
    let (mut x, mut y) = (guess, f(guess));
    for _ in 0..60 {
        if !y.is_finite() { break; }
        if y.abs() < 1e-11 { return Ok(x); }
        let h = 1e-6 * x.abs().max(1e-2);
        let slope = (f(x + h) - f(x - h)) / (2.0 * h);
        if slope == 0.0 || !slope.is_finite() { break; }
        let next = (x - y / slope).max(-0.999_999);
        if (next - x).abs() < 1e-13 * x.abs().max(1.0) { return Ok(next); }
        x = next; y = f(x);
    }
    // Newton's method failed: look for a change of sign and halve it.
    let points: Vec<f64> = [-0.99, -0.9, -0.7, -0.5, -0.3, -0.1, -0.03, 0.0, 0.01, 0.03, 0.06, 0.1, 0.2, 0.4, 0.8, 1.5, 3.0, 10.0, 100.0, 1000.0].into();
    let pair = points.windows(2).find(|w| f(w[0]) * f(w[1]) <= 0.0).ok_or(NumErr)?;
    let (mut lo, mut hi, up) = (pair[0], pair[1], f(pair[1]) > 0.0);
    for _ in 0..200 { let m = (lo + hi) / 2.0; if (f(m) > 0.0) == up { hi = m } else { lo = m } }
    Ok((lo + hi) / 2.0)
}
fn title_case(s: &str) -> String {
    let mut start = true;
    s.chars().map(|c| { let out: String = if start { c.to_uppercase().collect() } else { c.to_lowercase().collect() }; start = !c.is_alphabetic(); out }).collect()
}
fn sort_order(a: &Value, b: &Value, up: bool) -> Ordering {
    let last = |v: &Value| match v { Value::Empty => 2, Value::Err(_) => 1, _ => 0 };
    last(a).cmp(&last(b)).then_with(|| if last(a) > 0 { Ordering::Equal } else if up { compare(a, b) } else { compare(b, a) })
}

impl Ctx<'_> {
    /// Calls `f` for every number in the arguments. Text and booleans inside cells are skipped, as in Excel.
    fn each_num(&self, args: &[Val], f: &mut impl FnMut(f64)) -> R<()> {
        for v in args {
            let mut bad = None;
            let mut see = |v: &Value| match v { Value::Num(x) => f(*x), Value::Err(e) => { bad.get_or_insert(*e); } _ => {} };
            match v {
                Val::Area(s, a) => self.wb.for_each_in(*s, *a, |_, v| see(v)),
                Val::Grid(g) => g.v.iter().for_each(see),
                Val::One(v) => f(to_num(v)?),
                Val::Fn(_) => return Err(Calc),
            }
            if let Some(e) = bad { return Err(e); }
        }
        Ok(())
    }
    pub(crate) fn nums(&self, args: &[Val]) -> R<Vec<f64>> { let mut v = Vec::new(); self.each_num(args, &mut |x| v.push(x))?; Ok(v) }
    /// Every filled value in the arguments, in reading order.
    fn values(&self, args: &[Val]) -> Vec<Value> {
        let mut out = Vec::new();
        for v in args {
            match v {
                Val::Area(s, a) => { let mut l = Vec::new(); self.wb.for_each_in(*s, *a, |k, v| l.push((k, v.clone()))); if a.c0 != a.c1 { l.sort_by_key(|x| x.0); } out.extend(l.into_iter().map(|x| x.1)); }
                Val::Grid(g) => out.extend(g.v.iter().cloned()),
                Val::One(v) => out.push(v.clone()),
                Val::Fn(_) => out.push(Value::Err(Calc)),
            }
        }
        out
    }
    fn bools(&self, args: &[Val]) -> R<Vec<bool>> {
        let mut out = Vec::new();
        for v in args {
            if let Val::One(v) = v { out.push(to_bool(v)?); continue; }
            for v in self.values(std::slice::from_ref(v)) { match v { Value::Num(x) => out.push(x != 0.0), Value::Bool(x) => out.push(x), Value::Err(e) => return Err(e), _ => {} } }
        }
        if out.is_empty() { Err(Bad) } else { Ok(out) }
    }
    /// Pairs of numbers at the same place in two lists.
    fn pairs(&self, a: &Val, c: &Val) -> R<(Vec<f64>, Vec<f64>)> {
        let (a, c) = (self.grid(a)?, self.grid(c)?);
        if a.v.len() != c.v.len() { return Err(NA); }
        let mut out = (vec![], vec![]);
        for (x, y) in a.v.iter().zip(&c.v) { match (x, y) { (Value::Err(e), _) | (_, Value::Err(e)) => return Err(*e), (Value::Num(x), Value::Num(y)) => { out.0.push(*x); out.1.push(*y); } _ => {} } }
        if out.0.is_empty() { Err(Div0) } else { Ok(out) }
    }
    fn cells(&self, v: &Val) -> R<(usize, Rect)> { match v { Val::Area(s, a) => Ok((*s, *a)), Val::One(Value::Err(e)) => Err(*e), _ => Err(Bad) } }

    /// Calls `f` with the value from `pick` wherever all the conditions hold.
    fn where_all(&self, pick: Option<&Val>, conds: &[Val], f: &mut impl FnMut(&Value)) -> R<()> {
        if conds.len() % 2 != 0 { return Err(Bad); }
        let list: Vec<((usize, Rect), Criterion)> = conds.chunks(2).map(|p| Ok((self.cells(&p[0])?, Criterion::new(self.one(&p[1])?)))).collect::<R<_>>()?;
        let shape = list[0].0.1;
        if list.iter().any(|x| x.0.1.rows() != shape.rows() || x.0.1.cols() != shape.cols()) { return Err(Bad); }
        let out = match pick { Some(p) => { let p = self.cells(p)?; if (p.1.rows(), p.1.cols()) != (shape.rows(), shape.cols()) { return Err(Bad); } p } None => list[0].0 };
        let value = |(s, a): (usize, Rect), i: u32, j: u32| self.wb.value((s, a.r0 + i, a.c0 + j));
        // Walk the filled cells of a list whose condition an empty cell cannot meet, and check the rest there.
        if let Some(lead) = list.iter().position(|x| !x.1.matches(&Value::Empty)) {
            let (s, a) = list[lead].0;
            self.wb.for_each_in(s, a, |(r, c), v| {
                let (i, j) = (r - a.r0, c - a.c0);
                if list[lead].1.matches(v) && list.iter().enumerate().all(|(k, x)| k == lead || x.1.matches(value(x.0, i, j))) { f(value(out, i, j)); }
            });
        } else {
            // Every condition accepts blanks: nothing beyond the last used cell can matter except to a count.
            let mut n = shape;
            for x in list.iter().map(|x| x.0).chain([out]) { let t = self.trim(x.0, x.1); n.r1 = n.r1.min(shape.r0 + shape.rows() - 1).max(shape.r0 + t.rows() - 1); }
            let t = list.iter().map(|x| x.0).chain([out]).map(|x| self.trim(x.0, x.1)).fold((1, 1), |m, a| (m.0.max(a.rows()), m.1.max(a.cols())));
            for i in 0..t.0 { for j in 0..t.1 { if list.iter().all(|x| x.1.matches(value(x.0, i, j))) { f(value(out, i, j)); } } }
            if pick.is_none() { let rest = f64::from(shape.rows()) * f64::from(shape.cols()) - f64::from(t.0) * f64::from(t.1); if rest > 0.0 { f(&Value::Num(rest)); } }
        }
        Ok(())
    }
    fn picked(&self, pick: &Val, conds: &[Val]) -> R<Vec<f64>> {
        let (mut out, mut bad) = (vec![], None);
        self.where_all(Some(pick), conds, &mut |v| match v { Value::Num(x) => out.push(*x), Value::Err(e) => { bad.get_or_insert(*e); } _ => {} })?;
        bad.map_or(Ok(out), Err)
    }
    fn counted(&self, conds: &[Val]) -> R<Val> {
        // The count of blanks beyond the used cells comes as one number, so count by subtraction.
        if conds.len() == 2 {
            let ((s, a), c) = (self.cells(&conds[0])?, Criterion::new(self.one(&conds[1])?));
            let (mut hits, mut seen) = (0f64, 0f64);
            self.wb.for_each_in(s, a, |_, v| { seen += 1.0; if c.matches(v) { hits += 1.0; } });
            if c.matches(&Value::Empty) { hits += f64::from(a.rows()) * f64::from(a.cols()) - seen; }
            return n(hits);
        }
        let mut hits = 0.0;
        let first = self.cells(&conds[0])?;
        self.where_all(Some(&Val::Area(first.0, first.1)), conds, &mut |_| hits += 1.0)?;
        n(hits)
    }
    /// SUMIF lets the second range be any size: only its corner counts.
    fn sized(&self, like: &Val, v: Option<&Val>) -> R<Val> {
        let (s, a) = self.cells(like)?;
        let Some(v) = v else { return Ok(Val::Area(s, a)) };
        let (vs, va) = self.cells(v)?;
        Ok(Val::Area(vs, Rect { r0: va.r0, c0: va.c0, r1: (va.r0 + a.r1 - a.r0).min(MAX_ROWS - 1), c1: (va.c0 + a.c1 - a.c0).min(MAX_COLS - 1) }))
    }

    /// XMATCH: 0 exact, -1 exact or next smaller, 1 exact or next larger, 2 wildcard; `back` searches from the end.
    fn xmatch(&self, key: &Value, line: &Val, mode: i32, back: bool) -> R<u32> {
        let (h, w) = line.size();
        if h != 1 && w != 1 { return Err(Bad); }
        let plain = !matches!(key, Value::Text(s) if s.contains(['*', '?', '~']));
        if mode == 0 && !back && plain && *key != Value::Empty { return self.find(key, line, false); }
        let g = self.grid(line)?;
        let same = |v: &Value| std::mem::discriminant(v) == std::mem::discriminant(key);
        let order: Vec<usize> = if back { (0..g.v.len()).rev().collect() } else { (0..g.v.len()).collect() };
        let exact = order.iter().find(|i| same(&g.v[**i]) && match (key, &g.v[**i]) { (Value::Text(p), Value::Text(t)) if mode == 2 => wildcard(p, t), (k, v) => compare(k, v).is_eq() });
        if let Some(i) = exact { return Ok(*i as u32); }
        let mut best: Option<usize> = None;
        for &i in &order {
            let v = &g.v[i];
            let side = compare(v, key);
            if !same(v) || !(mode == -1 && side.is_lt() || mode == 1 && side.is_gt()) { continue; }
            if best.is_none_or(|j| { let o = compare(v, &g.v[j]); if mode == -1 { o.is_gt() } else { o.is_lt() } }) { best = Some(i); }
        }
        best.map(|i| i as u32).ok_or(NA)
    }
    /// One row or column out of a block, or a single cell.
    fn part(&self, v: &Val, r: Option<u32>, c: Option<u32>) -> R<Val> {
        if let Val::Area(s, a) = v {
            return Ok(Val::Area(*s, Rect { r0: a.r0 + r.unwrap_or(0), r1: r.map_or(a.r1, |r| a.r0 + r), c0: a.c0 + c.unwrap_or(0), c1: c.map_or(a.c1, |c| a.c0 + c) }));
        }
        let g = self.grid(v)?;
        let (rs, cs): (Vec<u32>, Vec<u32>) = (r.map_or((0..g.h).collect(), |r| vec![r]), c.map_or((0..g.w).collect(), |c| vec![c]));
        Ok(Val::Grid(Grid { h: rs.len() as u32, w: cs.len() as u32, v: rs.iter().flat_map(|r| cs.iter().map(|c| g.at(*r, *c).clone())).collect() }))
    }
    fn random(&self) -> f64 {
        let mut x = self.cache.seed.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.cache.seed.set(x);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    pub(crate) fn holidays(&self, v: Option<&Val>) -> R<Vec<i64>> { let mut d: Vec<i64> = match v { Some(v) => self.nums(std::slice::from_ref(v))?.iter().map(|x| x.floor() as i64).collect(), None => vec![] }; d.sort_unstable(); Ok(d) }

    pub(crate) fn call(&self, name: &str, a: &[Val]) -> R<Val> {
        let num = |i: usize| self.num(&a[i]);
        let opt = |i: usize, d: f64| self.num_or(a.get(i), d);
        let text = |i: usize| self.text(&a[i]);
        let flag = |i: usize, d: bool| match a.get(i) { None | Some(Val::One(Value::Empty)) => Ok(d), Some(v) => self.bool(v) };
        let val = |r: R<Value>| r.map(Val::One);
        match name {
            "AND" => b(self.bools(a)?.into_iter().all(|x| x)),
            "OR" => b(self.bools(a)?.into_iter().any(|x| x)),
            "XOR" => b(self.bools(a)?.into_iter().filter(|x| *x).count() % 2 == 1),
            "NOT" => b(!self.bool(&a[0])?),
            "TRUE" => b(true),
            "FALSE" => b(false),
            "NA" => Err(NA),
            "ISBLANK" => b(matches!(self.one(&a[0]), Ok(Value::Empty))),
            "ISNUMBER" => b(matches!(self.one(&a[0]), Ok(Value::Num(_)))),
            "ISTEXT" => b(matches!(self.one(&a[0]), Ok(Value::Text(_)))),
            "ISNONTEXT" => b(!matches!(self.one(&a[0]), Ok(Value::Text(_)))),
            "ISLOGICAL" => b(matches!(self.one(&a[0]), Ok(Value::Bool(_)))),
            "ISERROR" => b(self.one(&a[0]).is_err()),
            "ISERR" => b(matches!(self.one(&a[0]), Err(e) if e != NA)),
            "ISNA" => b(matches!(self.one(&a[0]), Err(NA))),
            "ISREF" => b(matches!(a[0], Val::Area(..))),
            "ERROR.TYPE" => match self.one(&a[0]) { Err(e) => n(match e { ErrorKind::Null => 1., Div0 => 2., Bad => 3., Ref => 4., ErrorKind::Name => 5., NumErr => 6., NA => 7., ErrorKind::Spill => 9., _ => 14. }), Ok(_) => Err(NA) },
            "TYPE" => n(if a[0].many() { 64. } else { match self.one(&a[0]) { Ok(Value::Text(_)) => 2., Ok(Value::Bool(_)) => 4., Err(_) => 16., _ => 1. } }),
            "N" => n(match self.one(&a[0])? { Value::Num(x) => x, Value::Bool(true) => 1.0, _ => 0.0 }),
            "T" => t(match self.one(&a[0])? { Value::Text(s) => s, _ => String::new() }),
            "ISEVEN" => b(num(0)?.trunc() % 2.0 == 0.0),
            "ISODD" => b(num(0)?.trunc() % 2.0 != 0.0),

            "SUM" => { let mut s = 0.0; self.each_num(a, &mut |x| s += x)?; n(s) }
            "SUMSQ" => { let mut s = 0.0; self.each_num(a, &mut |x| s += x * x)?; n(s) }
            "PRODUCT" => { let v = self.nums(a)?; n(if v.is_empty() { 0.0 } else { v.iter().product() }) }
            "AVERAGE" => { let (mut s, mut k) = (0.0, 0u32); self.each_num(a, &mut |x| { s += x; k += 1; })?; if k == 0 { Err(Div0) } else { n(s / f64::from(k)) } }
            "AVERAGEA" => { let v: Vec<f64> = self.values(a).into_iter().filter(|v| *v != Value::Empty).map(|v| match v { Value::Text(_) => Ok(0.0), v => to_num(&v) }).collect::<R<_>>()?; n(mean(&v)?) }
            "MIN" => { let mut m: Option<f64> = None; self.each_num(a, &mut |x| m = Some(m.map_or(x, |m| m.min(x))))?; n(m.unwrap_or(0.0)) }
            "MAX" => { let mut m: Option<f64> = None; self.each_num(a, &mut |x| m = Some(m.map_or(x, |m| m.max(x))))?; n(m.unwrap_or(0.0)) }
            "COUNT" | "COUNTA" => {
                let all = name == "COUNTA";
                let mut k = 0f64;
                for v in a {
                    let mut see = |v: &Value| if if all { *v != Value::Empty } else { matches!(v, Value::Num(_)) } { k += 1.0 };
                    match v {
                        Val::Area(s, r) => self.wb.for_each_in(*s, *r, |_, v| see(v)),
                        Val::Grid(g) => g.v.iter().for_each(see),
                        Val::One(v) => if all || to_num(v).is_ok() { k += 1.0 },
                        Val::Fn(_) => {}
                    }
                }
                n(k)
            }
            "COUNTBLANK" => {
                let (s, r) = self.cells(&a[0])?;
                let mut filled = 0f64;
                self.wb.for_each_in(s, r, |_, v| if *v != Value::Text(String::new()) { filled += 1.0 });
                n(f64::from(r.rows()) * f64::from(r.cols()) - filled)
            }
            "SUMIF" => n(self.picked(&self.sized(&a[0], a.get(2))?, &a[..2])?.iter().sum()),
            "AVERAGEIF" => n(mean(&self.picked(&self.sized(&a[0], a.get(2))?, &a[..2])?)?),
            "COUNTIF" | "COUNTIFS" => self.counted(a),
            "SUMIFS" => n(self.picked(&a[0], &a[1..])?.iter().sum()),
            "AVERAGEIFS" => n(mean(&self.picked(&a[0], &a[1..])?)?),
            "MINIFS" => n(self.picked(&a[0], &a[1..])?.into_iter().reduce(f64::min).unwrap_or(0.0)),
            "MAXIFS" => n(self.picked(&a[0], &a[1..])?.into_iter().reduce(f64::max).unwrap_or(0.0)),
            "SUMPRODUCT" => {
                let g: Vec<Grid> = a.iter().map(|v| self.grid(v)).collect::<R<_>>()?;
                let len = g.iter().map(|g| g.v.len()).max().unwrap_or(0);
                // Trimmed whole columns can differ in length; missing cells count as zero.
                if a.iter().any(|v| v.size() != a[0].size()) { return Err(Bad); }
                let mut s = 0.0;
                for i in 0..len { let mut p = 1.0; for g in &g { p *= match g.v.get(i) { Some(Value::Num(x)) => *x, Some(Value::Err(e)) => return Err(*e), _ => 0.0 }; } s += p; }
                n(s)
            }
            "SUBTOTAL" | "AGGREGATE" => {
                let code = num(0)? as i64;
                let (skip_hidden, rest) = if name == "SUBTOTAL" { (code > 100, &a[1..]) } else { (matches!(num(1)? as i64, 1 | 3 | 5 | 7), &a[2..]) };
                let ignore_errors = name == "AGGREGATE" && matches!(num(1)? as i64, 2 | 3 | 6 | 7);
                let mut v = Vec::new();
                for x in rest {
                    let (s, r) = self.cells(x)?;
                    self.wb.for_each_in(s, r, |(r, c), x| {
                        // Rows the filter hides never count, and neither do other subtotals.
                        let out = self.wb.row_hidden(s, r, !skip_hidden) || self.wb.input((s, r, c)).to_ascii_uppercase().starts_with("=SUBTOTAL(") || ignore_errors && matches!(x, Value::Err(_));
                        if !out { v.push(x.clone()); }
                    });
                }
                let f = ["", "AVERAGE", "COUNT", "COUNTA", "MAX", "MIN", "PRODUCT", "STDEV", "STDEVP", "SUM", "VAR", "VARP", "MEDIAN"].get((code % 100) as usize).filter(|f| !f.is_empty()).ok_or(Bad)?;
                self.call(f, &[Val::Grid(Grid { h: v.len() as u32, w: 1, v })])
            }

            "MEDIAN" => { let v = sorted(self.nums(a)?); if v.is_empty() { return Err(NumErr); } n(percentile(&v, 0.5, false)?) }
            "MODE" | "MODE.SNGL" => {
                let v = self.nums(a)?;
                let mut seen: HashMap<u64, usize> = HashMap::new();
                for x in &v { *seen.entry(x.to_bits()).or_default() += 1; }
                let top = seen.values().copied().max().filter(|k| *k > 1).ok_or(NA)?;
                n(*v.iter().find(|x| seen[&x.to_bits()] == top).unwrap())
            }
            "STDEV" | "STDEV.S" | "VAR" | "VAR.S" | "STDEV.P" | "STDEVP" | "VAR.P" | "VARP" => {
                let v = self.nums(a)?;
                let k = v.len() as f64 - if name.ends_with('P') { 0.0 } else { 1.0 };
                if k <= 0.0 { return Err(Div0); }
                let x = devsq(&v)? / k;
                n(if name.starts_with('S') { x.sqrt() } else { x })
            }
            "GEOMEAN" => { let v = self.nums(a)?; if v.iter().any(|x| *x <= 0.0) { return Err(NumErr); } n((mean(&v.iter().map(|x| x.ln()).collect::<Vec<_>>())?).exp()) }
            "HARMEAN" => { let v = self.nums(a)?; if v.iter().any(|x| *x <= 0.0) { return Err(NumErr); } n(1.0 / mean(&v.iter().map(|x| 1.0 / x).collect::<Vec<_>>())?) }
            "AVEDEV" => { let v = self.nums(a)?; let m = mean(&v)?; n(mean(&v.iter().map(|x| (x - m).abs()).collect::<Vec<_>>())?) }
            "DEVSQ" => n(devsq(&self.nums(a)?)?),
            "SKEW" | "KURT" => {
                let v = self.nums(a)?;
                let (k, m) = (v.len() as f64, mean(&v)?);
                if k < if name == "SKEW" { 3.0 } else { 4.0 } { return Err(Div0); }
                let s = (devsq(&v)? / (k - 1.0)).sqrt();
                if s == 0.0 { return Err(Div0); }
                if name == "SKEW" { n(k / ((k - 1.0) * (k - 2.0)) * v.iter().map(|x| ((x - m) / s).powi(3)).sum::<f64>()) }
                else { n(k * (k + 1.0) / ((k - 1.0) * (k - 2.0) * (k - 3.0)) * v.iter().map(|x| ((x - m) / s).powi(4)).sum::<f64>() - 3.0 * (k - 1.0).powi(2) / ((k - 2.0) * (k - 3.0))) }
            }
            "LARGE" | "SMALL" => {
                let v = sorted(self.nums(&a[..1])?);
                let k = num(1)?.ceil();
                if k < 1.0 || k > v.len() as f64 { return Err(NumErr); }
                n(v[if name == "SMALL" { k as usize - 1 } else { v.len() - k as usize }])
            }
            "RANK" | "RANK.EQ" | "RANK.AVG" => {
                let (x, v, up) = (num(0)?, self.nums(&a[1..2])?, opt(2, 0.0)? != 0.0);
                let same = v.iter().filter(|y| **y == x).count();
                if same == 0 { return Err(NA); }
                let ahead = v.iter().filter(|y| if up { **y < x } else { **y > x }).count() as f64 + 1.0;
                n(if name == "RANK.AVG" { ahead + (same as f64 - 1.0) / 2.0 } else { ahead })
            }
            "PERCENTILE" | "PERCENTILE.INC" | "PERCENTILE.EXC" => n(percentile(&sorted(self.nums(&a[..1])?), num(1)?, name.ends_with("EXC"))?),
            "QUARTILE" | "QUARTILE.INC" | "QUARTILE.EXC" => n(percentile(&sorted(self.nums(&a[..1])?), num(1)?.trunc() / 4.0, name.ends_with("EXC"))?),
            "PERCENTRANK" | "PERCENTRANK.INC" => {
                let (v, x) = (sorted(self.nums(&a[..1])?), num(1)?);
                if v.is_empty() || x < v[0] || x > v[v.len() - 1] { return Err(NA); }
                if v.len() == 1 { return n(1.0); }
                let i = v.iter().rposition(|y| *y <= x).unwrap();
                let i0 = v.iter().position(|y| *y == v[i]).unwrap() as f64;
                let p = if v[i] == x { i0 } else { i as f64 + (x - v[i]) / (v[i + 1] - v[i]) } / (v.len() as f64 - 1.0);
                let scale = 10f64.powf(opt(2, 3.0)?);
                n((p * scale + 1e-9).floor() / scale)
            }
            "TRIMMEAN" => { let (v, p) = (sorted(self.nums(&a[..1])?), num(1)?); if !(0.0..1.0).contains(&p) { return Err(NumErr); } let cut = (v.len() as f64 * p / 2.0).floor() as usize; n(mean(&v[cut..v.len() - cut])?) }
            "CORREL" | "PEARSON" | "RSQ" | "SLOPE" | "INTERCEPT" | "COVAR" | "COVARIANCE.P" | "COVARIANCE.S" | "FORECAST" | "FORECAST.LINEAR" => {
                let k = usize::from(name.starts_with("FORECAST"));
                let (y, x) = self.pairs(&a[k], &a[k + 1])?;
                let (my, mx) = (mean(&y)?, mean(&x)?);
                let sxy: f64 = x.iter().zip(&y).map(|(x, y)| (x - mx) * (y - my)).sum();
                let (sxx, syy) = (devsq(&x)?, devsq(&y)?);
                let over = |a: f64, b: f64| if b == 0.0 { Err(Div0) } else { Ok(a / b) };
                n(match name {
                    "CORREL" | "PEARSON" => over(sxy, (sxx * syy).sqrt())?,
                    "RSQ" => over(sxy * sxy, sxx * syy)?,
                    "SLOPE" => over(sxy, sxx)?,
                    "INTERCEPT" => my - over(sxy, sxx)? * mx,
                    "COVAR" | "COVARIANCE.P" => sxy / x.len() as f64,
                    "COVARIANCE.S" => over(sxy, x.len() as f64 - 1.0)?,
                    _ => my + over(sxy, sxx)? * (num(0)? - mx),
                })
            }
            "FREQUENCY" => {
                let (v, bins) = (self.nums(&a[..1])?, sorted(self.nums(&a[1..2])?));
                let mut k = vec![0f64; bins.len() + 1];
                for x in v { k[bins.iter().position(|b| x <= *b).unwrap_or(bins.len())] += 1.0; }
                Ok(Val::Grid(Grid { h: k.len() as u32, w: 1, v: k.into_iter().map(Value::Num).collect() }))
            }
            "NORM.DIST" | "NORMDIST" | "NORM.S.DIST" | "NORMSDIST" => {
                let full = a.len() == 4;
                let (m, s) = if full { (num(1)?, num(2)?) } else { (0.0, 1.0) };
                if s <= 0.0 { return Err(NumErr); }
                let z = (num(0)? - m) / s;
                let sum = if full { self.bool(&a[3])? } else { flag(1, true)? };
                n(if sum { phi(z) } else { (-z * z / 2.0).exp() / (s * (2.0 * std::f64::consts::PI).sqrt()) })
            }
            "NORM.INV" | "NORMINV" => { if num(2)? <= 0.0 { return Err(NumErr); } n(num(1)? + num(2)? * phi_inv(num(0)?)?) }
            "NORM.S.INV" | "NORMSINV" => n(phi_inv(num(0)?)?),
            "STANDARDIZE" => { if num(2)? <= 0.0 { return Err(NumErr); } n((num(0)? - num(1)?) / num(2)?) }

            "ROUND" => val(round_to(num(0)?, opt(1, 0.0)?, Ordering::Equal)),
            "ROUNDUP" => val(round_to(num(0)?, opt(1, 0.0)?, Ordering::Greater)),
            "ROUNDDOWN" | "TRUNC" => val(round_to(num(0)?, opt(1, 0.0)?, Ordering::Less)),
            "INT" => n(num(0)?.floor()),
            "ABS" => n(num(0)?.abs()),
            "SIGN" => n(match num(0)? { 0.0 => 0.0, x => x.signum() }),
            "SQRT" => n(num(0)?.sqrt()),
            "SQRTPI" => n((num(0)? * std::f64::consts::PI).sqrt()),
            "POWER" => val(power(num(0)?, num(1)?)),
            "EXP" => n(num(0)?.exp()),
            "LN" => n(num(0)?.ln()),
            "LOG10" => n(num(0)?.log10()),
            "LOG" => { let (x, base) = (num(0)?, opt(1, 10.0)?); if base == 1.0 { Err(Div0) } else if base == 10.0 { n(x.log10()) } else { n(x.ln() / base.ln()) } }
            "MOD" => { let (x, y) = (num(0)?, num(1)?); if y == 0.0 { Err(Div0) } else { n(x - y * (x / y).floor()) } }
            "QUOTIENT" => { let (x, y) = (num(0)?, num(1)?); if y == 0.0 { Err(Div0) } else { n((x / y).trunc()) } }
            "PI" => n(std::f64::consts::PI),
            "CEILING" | "FLOOR" | "CEILING.MATH" | "FLOOR.MATH" | "MROUND" => {
                let x = num(0)?;
                let mut step = opt(1, 1.0)?;
                if step == 0.0 { return if name == "FLOOR" { Err(Div0) } else { n(0.0) }; }
                if !name.ends_with("MATH") && x > 0.0 && step < 0.0 || name == "MROUND" && x * step < 0.0 { return Err(NumErr); }
                if name.ends_with("MATH") { step = step.abs(); if x < 0.0 && opt(2, 0.0)? != 0.0 { step = -step; } }
                // Clears binary noise first, so CEILING(0.3,0.1) stays 0.3.
                let k: f64 = format!("{:.13e}", x / step).parse().unwrap_or(x / step);
                let k = match name { "MROUND" => k.round(), _ if name.starts_with('C') => k.ceil(), _ => k.floor() };
                n(format!("{:.14e}", k * step).parse().unwrap_or(k * step))
            }
            "EVEN" => { let x = num(0)?; n((x.abs() / 2.0).ceil() * 2.0 * if x < 0.0 { -1.0 } else { 1.0 }) }
            "ODD" => { let x = num(0)?; n((((x.abs() - 1.0) / 2.0).ceil().max(0.0) * 2.0 + 1.0) * if x < 0.0 { -1.0 } else { 1.0 }) }
            "GCD" | "LCM" => {
                let v = self.nums(a)?;
                if v.iter().any(|x| *x < 0.0 || *x > 9e15) { return Err(NumErr); }
                let gcd = |mut x: u64, mut y: u64| { while y > 0 { (x, y) = (y, x % y); } x };
                let mut out: Option<u64> = None;
                for x in v.iter().map(|x| *x as u64) { out = Some(match out { None => x, Some(o) if name == "GCD" => gcd(o, x), Some(o) => if o == 0 || x == 0 { 0 } else { (o / gcd(o, x)).checked_mul(x).ok_or(NumErr)? } }); }
                n(out.unwrap_or(0) as f64)
            }
            "FACT" => { let x = num(0)?.trunc(); if !(0.0..=170.0).contains(&x) { return Err(NumErr); } n((1..=x as u32).map(f64::from).product()) }
            "COMBIN" | "PERMUT" => {
                let (x, k) = (num(0)?.trunc(), num(1)?.trunc());
                if x < 0.0 || k < 0.0 || k > x || k > 1e6 { return Err(NumErr); }
                let k = if name == "COMBIN" { k.min(x - k) } else { k };
                n((0..k as u64).fold(1.0, |p, i| p * (x - i as f64) / if name == "COMBIN" { i as f64 + 1.0 } else { 1.0 }).round())
            }
            "RAND" => n(self.random()),
            "RANDBETWEEN" => { let (lo, hi) = (num(0)?.ceil(), num(1)?.floor()); if lo > hi { return Err(NumErr); } n(lo + (self.random() * (hi - lo + 1.0)).floor()) }
            "RANDARRAY" => {
                let (h, w, lo, hi, whole) = (opt(0, 1.0)?, opt(1, 1.0)?, opt(2, 0.0)?, opt(3, 1.0)?, flag(4, false)?);
                if h < 1.0 || w < 1.0 || h * w > 1e6 || lo > hi { return Err(Bad); }
                let (h, w) = (h as u32, w as u32);
                Ok(Val::Grid(Grid { h, w, v: (0..h * w).map(|_| Value::Num(if whole { lo + (self.random() * (hi - lo + 1.0)).floor() } else { lo + self.random() * (hi - lo) })).collect() }))
            }
            "SIN" => n(num(0)?.sin()), "COS" => n(num(0)?.cos()), "TAN" => n(num(0)?.tan()), "ASIN" => n(num(0)?.asin()), "ACOS" => n(num(0)?.acos()), "ATAN" => n(num(0)?.atan()),
            "ATAN2" => { let (x, y) = (num(0)?, num(1)?); if x == 0.0 && y == 0.0 { return Err(Div0); } n(y.atan2(x)) }
            "SINH" => n(num(0)?.sinh()), "COSH" => n(num(0)?.cosh()), "TANH" => n(num(0)?.tanh()),
            "DEGREES" => n(num(0)?.to_degrees()), "RADIANS" => n(num(0)?.to_radians()),
            "ROMAN" => {
                let mut x = num(0)?.trunc();
                if !(0.0..4000.0).contains(&x) { return Err(Bad); }
                let mut s = String::new();
                for (v, r) in ROMAN { while x >= v { s.push_str(r); x -= v; } }
                t(s)
            }
            "ARABIC" => {
                let up = text(0)?.trim().to_uppercase();
                let (mut s, mut x) = (up.as_str(), 0.0);
                while !s.is_empty() { let (v, r) = ROMAN.into_iter().find(|r| s.starts_with(r.1)).ok_or(Bad)?; x += v; s = &s[r.len()..]; }
                n(x)
            }
            "BASE" => {
                let (mut x, base, width) = (num(0)?.trunc(), num(1)? as u64, count(opt(2, 0.0)?)?.min(255));
                if !(0.0..9e15).contains(&x) || !(2..=36).contains(&base) { return Err(NumErr); }
                let mut s = Vec::new();
                while x >= 1.0 { s.push(char::from_digit((x as u64 % base) as u32, base as u32).unwrap().to_ascii_uppercase()); x = (x as u64 / base) as f64; }
                while s.len() < width.max(1) { s.push('0'); }
                t(s.into_iter().rev().collect::<String>())
            }
            "DECIMAL" => { let base = num(1)? as u32; if !(2..=36).contains(&base) { return Err(NumErr); } n(u64::from_str_radix(text(0)?.trim(), base).map_err(|_| NumErr)? as f64) }
            "MMULT" => {
                let (x, y) = (self.grid(&a[0])?, self.grid(&a[1])?);
                if x.w != y.h || u64::from(x.h) * u64::from(y.w) * u64::from(x.w) > 50_000_000 { return Err(Bad); }
                let at = |g: &Grid, r, c| match g.at(r, c) { Value::Num(x) => Ok(*x), Value::Err(e) => Err(*e), _ => Err(Bad) };
                let mut v = Vec::new();
                for r in 0..x.h { for c in 0..y.w { let mut s = 0.0; for k in 0..x.w { s += at(&x, r, k)? * at(&y, k, c)?; } v.push(Value::Num(s)); } }
                Ok(Val::Grid(Grid { h: x.h, w: y.w, v }))
            }

            "LEN" => n(text(0)?.chars().count() as f64),
            "UPPER" => t(text(0)?.to_uppercase()),
            "LOWER" => t(text(0)?.to_lowercase()),
            "PROPER" => t(title_case(&text(0)?)),
            "TRIM" => t(text(0)?.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")),
            "CLEAN" => t(text(0)?.chars().filter(|c| !c.is_control()).collect::<String>()),
            "LEFT" | "RIGHT" => {
                let (s, k) = (text(0)?, count(opt(1, 1.0)?)?);
                let skip = if name == "LEFT" { 0 } else { s.chars().count().saturating_sub(k) };
                t(s.chars().skip(skip).take(k).collect::<String>())
            }
            "MID" => { let from = count(num(1)?)?; if from == 0 { return Err(Bad); } t(text(0)?.chars().skip(from - 1).take(count(num(2)?)?).collect::<String>()) }
            "CONCATENATE" | "CONCAT" => { let mut s = String::new(); for v in self.values(a) { s += &to_text(&v)?; } t(s) }
            "TEXTJOIN" => {
                let (sep, skip) = (text(0)?, self.bool(&a[1])?);
                let mut l = Vec::new();
                for v in &a[2..] { let g = self.grid(v)?; for v in &g.v { let s = to_text(v)?; if !(skip && s.is_empty()) { l.push(s); } } }
                t(l.join(&sep))
            }
            "TEXT" => { let v = self.one(&a[0])?; let v = match &v { Value::Text(s) => parse_number(s).map_or(v.clone(), |x| Value::Num(x.0)), Value::Empty => Value::Num(0.0), _ => v }; t(numfmt::apply(&text(1)?, &v).0.replace(numfmt::STRETCH, "")) }
            "VALUE" => n(num(0)?),
            "NUMBERVALUE" => {
                let (s, d, g) = (text(0)?, if a.len() > 1 { text(1)? } else { ".".into() }, if a.len() > 2 { text(2)? } else { ",".into() });
                let s = s.replace(' ', "").replace(&g, "").replace(&d, ".");
                let p = s.matches('%').count() as i32;
                n(s.trim_end_matches('%').parse::<f64>().map_err(|_| Bad)? / 100f64.powi(p))
            }
            "SUBSTITUTE" => {
                let (s, old, new) = (text(0)?, text(1)?, text(2)?);
                if old.is_empty() { return t(s); }
                if a.len() < 4 { return t(s.replace(&old, &new)); }
                let k = num(3)?; if k < 1.0 { return Err(Bad); }
                t(match s.match_indices(&old).nth(k as usize - 1) { Some((i, _)) => format!("{}{new}{}", &s[..i], &s[i + old.len()..]), None => s })
            }
            "REPLACE" => { let (s, from, k) = (text(0)?, count(num(1)?)?, count(num(2)?)?); if from == 0 { return Err(Bad); } t(s.chars().take(from - 1).collect::<String>() + &text(3)? + &s.chars().skip(from - 1 + k).collect::<String>()) }
            "FIND" | "SEARCH" => {
                let (what, s, from) = (text(0)?, text(1)?, count(opt(2, 1.0)?)?);
                let c: Vec<char> = s.chars().collect();
                if from == 0 || from > c.len() + 1 { return Err(Bad); }
                let hit = |i: usize| { let rest: String = c[i..].iter().collect(); if name == "FIND" { rest.starts_with(&what) } else { wildcard(&format!("{what}*"), &rest) } };
                n((from - 1..=c.len()).find(|i| hit(*i)).ok_or(Bad)? as f64 + 1.0)
            }
            "REPT" => { let (s, k) = (text(0)?, count(num(1)?)?); if s.len() * k > 32_767 { return Err(Bad); } t(s.repeat(k)) }
            "CHAR" | "UNICHAR" => { let k = num(0)?; if k < 1.0 || name == "CHAR" && k > 255.0 { return Err(Bad); } t(char::from_u32(k as u32).ok_or(Bad)?.to_string()) }
            "CODE" | "UNICODE" => n(f64::from(u32::from(text(0)?.chars().next().ok_or(Bad)?))),
            "EXACT" => b(text(0)? == text(1)?),
            "FIXED" | "DOLLAR" => {
                let k = opt(1, 2.0)?.clamp(-20.0, 20.0);
                let x = to_num(&round_to(num(0)?, k, Ordering::Equal)?)?;
                let zeros = "0".repeat(k.max(0.0) as usize);
                let dot = if k > 0.0 { "." } else { "" };
                let code = if name == "DOLLAR" { format!("$#,##0{dot}{zeros};($#,##0{dot}{zeros})") } else if flag(2, false)? { format!("0{dot}{zeros}") } else { format!("#,##0{dot}{zeros}") };
                t(numfmt::apply(&code, &Value::Num(x)).0)
            }

            "TODAY" => n(self.now.floor()),
            "NOW" => n(self.now),
            "DATE" => {
                let part = |i: usize| num(i).map(|n| n.floor().clamp(-1e6, 1e6) as i64);
                let y = part(0)?;
                let d = date_to_serial(if (0..1900).contains(&y) { y + 1900 } else { y }, part(1)?, part(2)?);
                day(d)?;
                n(d)
            }
            "TIME" => { let s = num(0)? * 3600.0 + num(1)? * 60.0 + num(2)?; if s < 0.0 { return Err(NumErr); } n((s / 86_400.0).fract()) }
            "DATEVALUE" | "TIMEVALUE" => { let x = match self.one(&a[0])? { Value::Text(s) => crate::value::parse_typed(&s).filter(|x| x.2.is_some() || x.1 == crate::value::NumFmt::Date).ok_or(Bad)?.0, _ => return Err(Bad) }; n(if name == "DATEVALUE" { x.floor() } else { x.fract() }) }
            "YEAR" => n(day(num(0)?)?.0 as f64),
            "MONTH" => n(day(num(0)?)?.1 as f64),
            "DAY" => n(day(num(0)?)?.2 as f64),
            "HOUR" | "MINUTE" | "SECOND" => { let x = num(0)?; if x < 0.0 { return Err(NumErr); } let s = (x.fract() * 86_400.0).round() % 86_400.0; n(match name { "HOUR" => (s / 3600.0).floor(), "MINUTE" => (s / 60.0).floor() % 60.0, _ => s % 60.0 }) }
            "WEEKDAY" => {
                let d = num(0)?.floor();
                day(d)?;
                let first = match opt(1, 1.0)? as i64 { 1 | 17 => 1.0, 2 | 11 => 2.0, 3 => return n((d - 2.0).rem_euclid(7.0)), k @ 12..=16 => (k - 9) as f64, _ => return Err(NumErr) };
                n((d - first).rem_euclid(7.0) + 1.0)
            }
            "ISOWEEKNUM" => { let d = num(0)?; day(d)?; n(iso_week(d)) }
            "WEEKNUM" => {
                let (d, kind) = (num(0)?.floor(), opt(1, 1.0)? as i64);
                let (y, ..) = day(d)?;
                let first = match kind { 1 | 17 => 1.0, 2 | 11 => 2.0, 21 => return n(iso_week(d)), k @ 12..=16 => (k - 9) as f64, _ => return Err(NumErr) };
                let jan = date_to_serial(y, 1, 1);
                n(((d - jan + (jan - first).rem_euclid(7.0)) / 7.0).floor() + 1.0)
            }
            "EDATE" => n(months_on(num(0)?, num(1)?)?),
            "EOMONTH" => { let (y, m, _) = day(num(0)?)?; let k = m + num(1)?.clamp(-120_000.0, 120_000.0).trunc() as i64; let d = date_to_serial(y, k + 1, 1) - 1.0; day(d)?; n(d) }
            "DAYS" => n(num(0)?.floor() - num(1)?.floor()),
            "DAYS360" => {
                let ((y1, m1, d1), (y2, m2, d2)) = (day(num(0)?)?, day(num(1)?)?);
                let european = flag(2, false)?;
                let a1 = if d1 == 31 || !european && m1 == 2 && d1 == month_end(y1, 2) { 30 } else { d1 };
                let a2 = if d2 == 31 && (european || a1 >= 30) { 30 } else { d2 };
                n(((y2 - y1) * 360 + (m2 - m1) * 30 + a2 - a1) as f64)
            }
            "NETWORKDAYS" => {
                let (x, y) = (num(0)?.floor() as i64, num(1)?.floor() as i64);
                let (lo, hi, off) = (x.min(y), x.max(y), self.holidays(a.get(2))?);
                if hi - lo > 3_000_000 { return Err(NumErr); }
                let k = (lo..=hi).filter(|d| (d - 2).rem_euclid(7) < 5 && off.binary_search(d).is_err()).count() as f64;
                n(if x > y { -k } else { k })
            }
            "WORKDAY" => {
                let (mut d, mut k, off) = (num(0)?.floor() as i64, num(1)?.trunc() as i64, self.holidays(a.get(2))?);
                if k.abs() > 2_000_000 { return Err(NumErr); }
                let step = k.signum();
                while k != 0 { d += step; if (d - 2).rem_euclid(7) < 5 && off.binary_search(&d).is_err() { k -= step; } }
                day(d as f64)?;
                n(d as f64)
            }
            "DATEDIF" => {
                let (x, y) = (num(0)?.floor(), num(1)?.floor());
                if x > y { return Err(NumErr); }
                let ((y1, m1, d1), (y2, m2, d2)) = (day(x)?, day(y)?);
                let months = (y2 - y1) * 12 + m2 - m1 - i64::from(d2 < d1);
                n(match text(2)?.to_uppercase().as_str() {
                    "Y" => (months / 12) as f64, "M" => months as f64, "D" => y - x, "YM" => (months % 12) as f64,
                    "MD" => if d2 >= d1 { (d2 - d1) as f64 } else { (d2 + month_end(y2, m2 - 1) - d1).max(0) as f64 },
                    "YD" => { let s = date_to_serial(y2, m1, d1); y - if s > y { date_to_serial(y2 - 1, m1, d1) } else { s } }
                    _ => return Err(NumErr),
                })
            }
            "YEARFRAC" => {
                let (x, y) = { let (x, y) = (num(0)?.floor(), num(1)?.floor()); (x.min(y), x.max(y)) };
                match opt(2, 0.0)? as i64 {
                    k @ (0 | 4) => n(self.num(&self.call("DAYS360", &[Val::One(Value::Num(x)), Val::One(Value::Num(y)), Val::One(Value::Bool(k == 4))])?)? / 360.0),
                    1 => { let (y1, y2) = (day(x)?.0, day(y)?.0); let years = (y1..=y2).map(|y| date_to_serial(y + 1, 1, 1) - date_to_serial(y, 1, 1)).sum::<f64>() / (y2 - y1 + 1) as f64; n((y - x) / years) }
                    2 => n((y - x) / 360.0), 3 => n((y - x) / 365.0), _ => Err(NumErr),
                }
            }

            "INDEX" => {
                let (h, w) = a[0].size();
                let (mut r, mut c) = (count(num(1)?)?, count(opt(2, if h == 1 || w == 1 { 1.0 } else { 0.0 })?)?);
                // With one number, a single row is indexed across.
                if a.len() == 2 && h == 1 { (r, c) = (1, r); }
                if r > h as usize || c > w as usize { return Err(Ref); }
                self.part(&a[0], r.checked_sub(1).map(|r| r as u32), c.checked_sub(1).map(|c| c as u32))
            }
            "MATCH" => {
                let key = self.one(&a[0])?;
                let (h, w) = a[1].size();
                if h != 1 && w != 1 { return Err(NA); }
                let mode = opt(2, 1.0)?;
                if mode < 0.0 {
                    // Descending order: the last value that is not smaller.
                    let g = self.grid(&a[1])?;
                    let k = g.v.iter().take_while(|v| compare(v, &key).is_ge()).count();
                    return if k == 0 { Err(NA) } else { n(k as f64) };
                }
                n(f64::from(self.find(&key, &a[1], mode > 0.0)?) + 1.0)
            }
            "XMATCH" => n(f64::from(self.xmatch(&self.one(&a[0])?, &a[1], opt(2, 0.0)? as i32, opt(3, 1.0)? < 0.0)?) + 1.0),
            "VLOOKUP" | "HLOOKUP" => {
                let key = self.one(&a[0])?;
                let k = count(num(2)?)?;
                let down = name == "VLOOKUP";
                let (h, w) = a[1].size();
                if k == 0 { return Err(Bad); }
                if k > (if down { w } else { h }) as usize { return Err(Ref); }
                let k = k as u32 - 1;
                let approx = flag(3, true)?;
                let line = if down { self.part(&a[1], None, Some(0))? } else { self.part(&a[1], Some(0), None)? };
                let pos = self.find(&key, &line, approx)?;
                val(self.one(&if down { self.part(&a[1], Some(pos), Some(k))? } else { self.part(&a[1], Some(k), Some(pos))? }))
            }
            "XLOOKUP" => {
                let key = self.one(&a[0])?;
                let ((h, w), (rh, rw)) = (a[1].size(), a[2].size());
                let down = w == 1;
                if h != 1 && w != 1 || if down { h != rh } else { w != rw } { return Err(Bad); }
                match self.xmatch(&key, &a[1], opt(4, 0.0)? as i32, opt(5, 1.0)? < 0.0) {
                    Ok(p) => if down { self.part(&a[2], Some(p), None) } else { self.part(&a[2], None, Some(p)) },
                    Err(NA) if a.get(3).is_some_and(|v| !matches!(v, Val::One(Value::Empty))) => Ok(a[3].clone()),
                    Err(e) => Err(e),
                }
            }
            "LOOKUP" => {
                let key = self.one(&a[0])?;
                let (h, w) = a[1].size();
                let (line, out) = if a.len() > 2 { (a[1].clone(), a[2].clone()) } else if w > h { (self.part(&a[1], Some(0), None)?, self.part(&a[1], Some(h - 1), None)?) } else { (self.part(&a[1], None, Some(0))?, self.part(&a[1], None, Some(w - 1))?) };
                let p = self.find(&key, &line, true)?;
                val(self.one(&if out.size().1 == 1 { self.part(&out, Some(p), None)? } else { self.part(&out, None, Some(p))? }))
            }
            "OFFSET" => {
                let (s, r) = self.cells(&a[0])?;
                let (h, w) = (opt(3, r.rows().into())? as i64, opt(4, r.cols().into())? as i64);
                let (r0, c0) = (i64::from(r.r0) + num(1)? as i64, i64::from(r.c0) + num(2)? as i64);
                if h == 0 || w == 0 { return Err(Ref); }
                let (r0, r1) = if h > 0 { (r0, r0 + h - 1) } else { (r0 + h + 1, r0) };
                let (c0, c1) = if w > 0 { (c0, c0 + w - 1) } else { (c0 + w + 1, c0) };
                if r0 < 0 || c0 < 0 || r1 >= MAX_ROWS.into() || c1 >= MAX_COLS.into() { return Err(Ref); }
                Ok(Val::Area(s, Rect { r0: r0 as u32, c0: c0 as u32, r1: r1 as u32, c1: c1 as u32 }))
            }
            "INDIRECT" => match formula::parse(&text(0)?) { Ok(e @ (Expr::Area(_) | Expr::Name(_) | Expr::Spill(_))) => match self.ev(&e) { v @ Val::Area(..) => Ok(v), _ => Err(Ref) }, _ => Err(Ref) },
            "ROW" | "COLUMN" => {
                let row = name == "ROW";
                let Some(v) = a.first() else { return n(f64::from(if row { self.at.0 } else { self.at.1 }) + 1.0) };
                let (s, r) = self.cells(v)?;
                let r = self.trim(s, r);
                let k = if row { r.rows() } else { r.cols() };
                let v: Vec<Value> = (0..k).map(|i| Value::Num(f64::from(i + 1 + if row { r.r0 } else { r.c0 }))).collect();
                Ok(Val::Grid(if row { Grid { h: k, w: 1, v } } else { Grid { h: 1, w: k, v } }))
            }
            "ROWS" => n(a[0].size().0.into()),
            "COLUMNS" => n(a[0].size().1.into()),
            "ADDRESS" => {
                let (r, c, kind) = (num(0)?, num(1)?, opt(2, 1.0)? as i64);
                if r < 1.0 || c < 1.0 || r > MAX_ROWS.into() || c > MAX_COLS.into() { return Err(Bad); }
                let (dr, dc) = match kind { 1 => ("$", "$"), 2 => ("$", ""), 3 => ("", "$"), 4 => ("", ""), _ => return Err(Bad) };
                let cell = format!("{dc}{}{dr}{}", col_name(c as u32 - 1), r as u32);
                t(if a.len() > 4 { format!("{}!{cell}", formula::quote_sheet(&text(4)?)) } else { cell })
            }
            "SHEET" => n(self.sheet as f64 + 1.0),
            "SHEETS" => n(self.wb.sheet_names().len() as f64),
            "HYPERLINK" => val(self.one(a.get(1).unwrap_or(&a[0]))),

            "TRANSPOSE" => Ok(Val::Grid(self.grid(&a[0])?.flip())),
            "SEQUENCE" => {
                let (h, w, start, step) = (num(0)?.trunc(), opt(1, 1.0)?.trunc(), opt(2, 1.0)?, opt(3, 1.0)?);
                if h < 1.0 || w < 1.0 || h > MAX_ROWS.into() || w > MAX_COLS.into() || h * w > 2e6 { return Err(Calc); }
                Ok(Val::Grid(Grid { h: h as u32, w: w as u32, v: (0..(h * w) as u32).map(|i| Value::Num(start + step * f64::from(i))).collect() }))
            }
            "FILTER" => {
                let (g, keep) = (self.grid(&a[0])?, self.grid(&a[1])?);
                let test = |v: Option<&Value>| match v { None => Ok(false), Some(v) => to_bool(v) };
                let rows = if keep.w == 1 && (keep.h >= g.h || a[1].size().0 == a[0].size().0) {
                    let mut l = Vec::new(); for (i, r) in g.rows().enumerate() { if test(keep.v.get(i))? { l.push(r.to_vec()); } } l
                } else if keep.h == 1 && keep.w >= g.w {
                    let f = g.flip(); let mut l = Vec::new(); for (i, r) in f.rows().enumerate() { if test(keep.v.get(i))? { l.push(r.to_vec()); } }
                    if l.is_empty() { l } else { let g = Grid::from_rows(l)?.flip(); return Ok(Val::Grid(g)); }
                } else { return Err(Bad) };
                if rows.is_empty() { return a.get(2).cloned().ok_or(Calc); }
                Ok(Val::Grid(Grid::from_rows(rows)?))
            }
            "SORT" => {
                let across = flag(3, false)?;
                let g = self.grid(&a[0])?;
                let g = if across { g.flip() } else { g };
                let keys = match a.get(1) { None | Some(Val::One(Value::Empty)) => vec![1.0], Some(v) => self.nums(std::slice::from_ref(v))? };
                let ways = match a.get(2) { None | Some(Val::One(Value::Empty)) => vec![1.0], Some(v) => self.nums(std::slice::from_ref(v))? };
                if keys.iter().any(|k| *k < 1.0 || *k > g.w.into()) { return Err(Bad); }
                let mut rows: Vec<Vec<Value>> = g.rows().map(<[Value]>::to_vec).collect();
                rows.sort_by(|x, y| keys.iter().enumerate().map(|(i, k)| sort_order(&x[*k as usize - 1], &y[*k as usize - 1], *ways.get(i).or(ways.last()).unwrap_or(&1.0) >= 0.0)).find(|o| o.is_ne()).unwrap_or(Ordering::Equal));
                let g = Grid::from_rows(rows)?;
                Ok(Val::Grid(if across { g.flip() } else { g }))
            }
            "SORTBY" => {
                let g = self.grid(&a[0])?;
                let mut keys = Vec::new();
                for p in a[1..].chunks(2) { let k = self.grid(&p[0])?; if k.v.len() != g.h as usize { return Err(Bad); } keys.push((k, self.num_or(p.get(1), 1.0)? >= 0.0)); }
                let mut order: Vec<usize> = (0..g.h as usize).collect();
                order.sort_by(|x, y| keys.iter().map(|(k, up)| sort_order(&k.v[*x], &k.v[*y], *up)).find(|o| o.is_ne()).unwrap_or(Ordering::Equal));
                let w = g.w as usize;
                Ok(Val::Grid(Grid::from_rows(order.into_iter().map(|i| g.v[i * w..(i + 1) * w].to_vec()).collect())?))
            }
            "UNIQUE" => {
                let (across, once) = (flag(1, false)?, flag(2, false)?);
                let g = self.grid(&a[0])?;
                let g = if across { g.flip() } else { g };
                let mut seen: HashMap<String, usize> = HashMap::new();
                let mut rows: Vec<(&[Value], usize)> = Vec::new();
                for r in g.rows() {
                    let key: String = r.iter().map(|v| match v { Value::Text(s) => format!("t{}\u{1}", s.to_lowercase()), v => format!("{v:?}\u{1}") }).collect();
                    match seen.get(&key) { Some(i) => rows[*i].1 += 1, None => { seen.insert(key, rows.len()); rows.push((r, 1)); } }
                }
                let g = Grid::from_rows(rows.into_iter().filter(|r| !once || r.1 == 1).map(|r| r.0.to_vec()).collect())?;
                Ok(Val::Grid(if across { g.flip() } else { g }))
            }
            "TAKE" | "DROP" => {
                let g = self.grid(&a[0])?;
                let span = |k: Option<f64>, len: u32| -> R<(u32, u32)> {
                    let Some(k) = k else { return Ok((0, len)) };
                    let m = k.abs().min(len.into()) as u32;
                    let r = match (name == "TAKE", k >= 0.0) { (true, true) => (0, m), (true, false) => (len - m, len), (false, true) => (m, len), (false, false) => (0, len - m) };
                    if r.0 >= r.1 { Err(Calc) } else { Ok(r) }
                };
                let arg = |i: usize| match a.get(i) { None | Some(Val::One(Value::Empty)) => Ok(None), Some(v) => self.num(v).map(|x| Some(x.trunc())) };
                let ((r0, r1), (c0, c1)) = (span(arg(1)?, g.h)?, span(arg(2)?, g.w)?);
                Ok(Val::Grid(Grid::from_rows((r0..r1).map(|r| (c0..c1).map(|c| g.at(r, c).clone()).collect()).collect())?))
            }
            "VSTACK" => { let mut rows = Vec::new(); for v in a { rows.extend(self.grid(v)?.rows().map(<[Value]>::to_vec)); } Ok(Val::Grid(Grid::from_rows(rows)?)) }
            "HSTACK" => { let mut rows = Vec::new(); for v in a { rows.extend(self.grid(v)?.flip().rows().map(<[Value]>::to_vec)); } Ok(Val::Grid(Grid::from_rows(rows)?.flip())) }
            "CHOOSECOLS" | "CHOOSEROWS" => {
                let g = self.grid(&a[0])?;
                let g = if name == "CHOOSECOLS" { g.flip() } else { g };
                let mut rows = Vec::new();
                for k in self.nums(&a[1..])? { let i = if k < 0.0 { f64::from(g.h) + k } else { k - 1.0 }; if i < 0.0 || i >= g.h.into() { return Err(Bad); } rows.push(g.rows().nth(i as usize).unwrap().to_vec()); }
                let g = Grid::from_rows(rows)?;
                Ok(Val::Grid(if name == "CHOOSECOLS" { g.flip() } else { g }))
            }
            "TOCOL" | "TOROW" => {
                let skip = opt(1, 0.0)? as i64;
                let v: Vec<Value> = self.grid(&a[0])?.v.into_iter().filter(|v| !(skip & 1 == 1 && *v == Value::Empty || skip & 2 == 2 && matches!(v, Value::Err(_)))).collect();
                if v.is_empty() { return Err(Calc); }
                let k = v.len() as u32;
                Ok(Val::Grid(if name == "TOCOL" { Grid { h: k, w: 1, v } } else { Grid { h: 1, w: k, v } }))
            }

            "PMT" => n(pmt(num(0)?, num(1)?, num(2)?, opt(3, 0.0)?, opt(4, 0.0)?)?),
            "FV" => n(fv(num(0)?, num(1)?, num(2)?, opt(3, 0.0)?, opt(4, 0.0)?)),
            "PV" => {
                let (r, k, p, f, kind) = (num(0)?, num(1)?, num(2)?, opt(3, 0.0)?, opt(4, 0.0)?);
                if r == 0.0 { return n(-(f + p * k)); }
                let g = (1.0 + r).powf(k);
                n(-(f + p * (1.0 + r * kind) * (g - 1.0) / r) / g)
            }
            "NPER" => {
                let (r, p, pv, f, kind) = (num(0)?, num(1)?, num(2)?, opt(3, 0.0)?, opt(4, 0.0)?);
                if r == 0.0 { return if p == 0.0 { Err(NumErr) } else { n(-(pv + f) / p) }; }
                let z = p * (1.0 + r * kind) / r;
                n(((z - f) / (z + pv)).ln() / (1.0 + r).ln())
            }
            "RATE" => { let (k, p, pv, f, kind) = (num(0)?, num(1)?, num(2)?, opt(3, 0.0)?, opt(4, 0.0)?); let scale = pv.abs().max(p.abs()).max(f.abs()).max(1.0); n(solve(opt(5, 0.1)?, |r| (fv(if r.abs() < 1e-12 { 0.0 } else { r }, k, p, pv, kind) - f) / scale)?) }
            "IPMT" => n(ipmt(num(0)?, num(1)?, num(2)?, num(3)?, opt(4, 0.0)?, opt(5, 0.0)?)?),
            "PPMT" => n(pmt(num(0)?, num(2)?, num(3)?, opt(4, 0.0)?, opt(5, 0.0)?)? - ipmt(num(0)?, num(1)?, num(2)?, num(3)?, opt(4, 0.0)?, opt(5, 0.0)?)?),
            "CUMIPMT" | "CUMPRINC" => {
                let (r, k, pv, from, to, kind) = (num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, num(5)?);
                if r <= 0.0 || k <= 0.0 || pv <= 0.0 || from < 1.0 || from > to || to > k || k > 1e5 { return Err(NumErr); }
                let p = pmt(r, k, pv, 0.0, kind)?;
                let mut s = 0.0;
                for i in from as u32..=to as u32 { let x = ipmt(r, i.into(), k, pv, 0.0, kind)?; s += if name == "CUMIPMT" { x } else { p - x }; }
                n(s)
            }
            "NPV" => { let r = num(0)?; if r == -1.0 { return Err(Div0); } n(self.nums(&a[1..])?.iter().enumerate().map(|(i, x)| x / (1.0 + r).powi(i as i32 + 1)).sum()) }
            "IRR" => {
                let v = self.nums(&a[..1])?;
                if !v.iter().any(|x| *x > 0.0) || !v.iter().any(|x| *x < 0.0) { return Err(NumErr); }
                let scale = v.iter().fold(1.0, |m: f64, x| m.max(x.abs()));
                n(solve(opt(1, 0.1)?, |r| v.iter().enumerate().map(|(i, x)| x / scale / (1.0 + r).powi(i as i32)).sum())?)
            }
            "MIRR" => {
                let (v, f, r) = (self.nums(&a[..1])?, num(1)?, num(2)?);
                let k = v.len() as i32;
                let pos: f64 = v.iter().enumerate().filter(|x| *x.1 > 0.0).map(|(i, x)| x * (1.0 + r).powi(k - 1 - i as i32)).sum();
                let neg: f64 = v.iter().enumerate().filter(|x| *x.1 < 0.0).map(|(i, x)| x / (1.0 + f).powi(i as i32)).sum();
                if pos == 0.0 || neg == 0.0 { return Err(Div0); }
                n((-pos / neg).powf(1.0 / f64::from(k - 1)) - 1.0)
            }
            "XNPV" | "XIRR" => {
                let k = usize::from(name == "XNPV");
                let (v, d) = self.pairs(&a[k], &a[k + 1])?;
                let at = |r: f64| v.iter().zip(&d).map(|(x, t)| x / (1.0 + r).powf((t - d[0]) / 365.0)).sum::<f64>();
                if name == "XNPV" { return n(at(num(0)?)); }
                if !v.iter().any(|x| *x > 0.0) || !v.iter().any(|x| *x < 0.0) { return Err(NumErr); }
                let scale = v.iter().fold(1.0, |m: f64, x| m.max(x.abs()));
                n(solve(opt(2, 0.1)?, |r| at(r) / scale)?)
            }
            "SLN" => { if num(2)? == 0.0 { return Err(Div0); } n((num(0)? - num(1)?) / num(2)?) }
            "SYD" => { let (l, p) = (num(2)?, num(3)?); if l <= 0.0 || p < 1.0 || p > l { return Err(NumErr); } n((num(0)? - num(1)?) * (l - p + 1.0) * 2.0 / (l * (l + 1.0))) }
            "DDB" => {
                let (cost, salvage, life, per, f) = (num(0)?, num(1)?, num(2)?, num(3)?, opt(4, 2.0)?);
                if cost < 0.0 || salvage < 0.0 || life <= 0.0 || per < 1.0 || per > life { return Err(NumErr); }
                let (mut left, mut d) = (cost, 0.0);
                for _ in 0..per.min(1e5) as u32 { d = (left * f / life).min(left - salvage).max(0.0); left -= d; }
                n(d)
            }
            "EFFECT" => { let (r, k) = (num(0)?, num(1)?.trunc()); if r <= 0.0 || k < 1.0 { return Err(NumErr); } n((1.0 + r / k).powf(k) - 1.0) }
            "NOMINAL" => { let (r, k) = (num(0)?, num(1)?.trunc()); if r <= 0.0 || k < 1.0 { return Err(NumErr); } n(k * ((1.0 + r).powf(1.0 / k) - 1.0)) }
            _ => self.call_more(name, a),
        }
    }
}
const ROMAN: [(f64, &str); 13] = [(1000., "M"), (900., "CM"), (500., "D"), (400., "CD"), (100., "C"), (90., "XC"), (50., "L"), (40., "XL"), (10., "X"), (9., "IX"), (5., "V"), (4., "IV"), (1., "I")];

/// Whether a value meets a condition such as "greater than 5", for data validation and formatting.
pub(crate) fn meets(op: Op, v: &Value, than: &Value) -> bool { holds(op, compare(v, than)) }
