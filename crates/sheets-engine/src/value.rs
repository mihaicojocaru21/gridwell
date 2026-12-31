//! Cell values, how typed text becomes a value, and how a value is displayed.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind { Div0, Value, Ref, Name, NA, Num, Circular, Null, Spill, Calc }

impl ErrorKind {
    pub const ALL: [ErrorKind; 10] = [
        Self::Div0, Self::Value, Self::Ref, Self::Name, Self::NA, Self::Num, Self::Circular, Self::Null, Self::Spill, Self::Calc,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Div0 => "#DIV/0!",
            Self::Value => "#VALUE!",
            Self::Ref => "#REF!",
            Self::Name => "#NAME?",
            Self::NA => "#N/A",
            Self::Num => "#NUM!",
            Self::Circular => "#CIRC!",
            Self::Null => "#NULL!",
            Self::Spill => "#SPILL!",
            Self::Calc => "#CALC!",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Value {
    #[default]
    Empty,
    Num(f64),
    Text(String),
    Bool(bool),
    Err(ErrorKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumFmt { #[default] General, Number, Currency, Percent, Date, /** Uses `Format::code`. */ Custom }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align { Left, Center, Right }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VAlign { Top, Middle, Bottom }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineStyle { #[default] Thin, Medium, Thick, Dashed, Dotted, Double, Hair }
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Line { pub style: LineStyle, #[serde(skip_serializing_if = "Option::is_none")] pub color: Option<String> }

fn no(b: &bool) -> bool { !b }
fn zero(b: &u8) -> bool { *b == 0 }
fn level(b: &i8) -> bool { *b == 0 }
fn flat(b: &i16) -> bool { *b == 0 }
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Format {
    #[serde(skip_serializing_if = "no")] pub bold: bool,
    #[serde(skip_serializing_if = "no")] pub italic: bool,
    #[serde(skip_serializing_if = "no")] pub underline: bool,
    #[serde(skip_serializing_if = "no")] pub strike: bool,
    /// The underline is a double one.
    #[serde(skip_serializing_if = "no")] pub double: bool,
    /// 1 is superscript, -1 subscript.
    #[serde(skip_serializing_if = "level")] pub script: i8,
    /// Degrees upwards, from -90 to 90; 255 sets the letters below each other.
    #[serde(skip_serializing_if = "flat")] pub rotate: i16,
    #[serde(skip_serializing_if = "no")] pub shrink: bool,
    /// Can be changed on a protected sheet; and whether its formula is kept from sight there.
    #[serde(skip_serializing_if = "no")] pub unlocked: bool, #[serde(skip_serializing_if = "no")] pub veiled: bool,
    #[serde(skip_serializing_if = "no")] pub wrap: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub align: Option<Align>,
    #[serde(skip_serializing_if = "Option::is_none")] pub valign: Option<VAlign>,
    #[serde(skip_serializing_if = "zero")] pub indent: u8,
    pub num: NumFmt,
    #[serde(skip_serializing_if = "Option::is_none")] pub decimals: Option<u8>,
    /// Text and fill colours as "RRGGBB".
    #[serde(skip_serializing_if = "Option::is_none")] pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub fill: Option<String>,
    /// None means the default font, Calibri 11 as in Excel.
    #[serde(skip_serializing_if = "Option::is_none")] pub font: Option<String>,
    /// Tenths of a point, so 105 is 10.5.
    #[serde(skip_serializing_if = "Option::is_none")] pub size: Option<u16>,
    /// The currency symbol; None means "$".
    #[serde(skip_serializing_if = "Option::is_none")] pub symbol: Option<String>,
    /// The Excel format code when `num` is Custom.
    #[serde(skip_serializing_if = "Option::is_none")] pub code: Option<String>,
    /// Which edges have a line: 1 top, 2 right, 4 bottom, 8 left.
    #[serde(skip_serializing_if = "zero")] pub borders: u8,
    /// How those lines look, in the same order. None means thin and automatic.
    #[serde(skip_serializing_if = "Option::is_none")] pub lines: Option<Box<[Line; 4]>>,
}
impl Format {
    /// Whether numbers are shown as dates or times.
    pub fn is_date(&self) -> bool { self.num == NumFmt::Date || self.num == NumFmt::Custom && self.code.as_deref().is_some_and(crate::numfmt::is_date) }
}

// Dates are day numbers counted from 1899-12-30, as in Excel (from March 1900 on).
pub fn date_to_serial(y: i64, m: i64, d: i64) -> f64 {
    // Months outside 1..=12 roll over into neighbouring years.
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468 + 25_569) as f64
}

pub fn serial_to_date(serial: f64) -> Option<(i64, i64, i64)> {
    if !(0.0..2_958_466.0).contains(&serial) { return None; }
    let z = serial.floor() as i64 - 25_569 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    Some((yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1))
}

fn checked_date(y: i64, m: i64, d: i64) -> Option<f64> {
    if !(1900..=9999).contains(&y) { return None; }
    let serial = date_to_serial(y, m, d);
    // The round trip rejects dates such as 2026-02-31.
    (serial_to_date(serial) == Some((y, m, d))).then_some(serial)
}
fn parse_date(s: &str) -> Option<f64> {
    let parts = |sep| s.split(sep).map(|p: &str| {
        (!p.is_empty() && p.len() <= 4 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<i64>().ok()).flatten()
    }).collect::<Option<Vec<_>>>();
    if let Some(&[y, m, d]) = parts('-').as_deref() { return checked_date(y, m, d); }
    if let Some(&[d, m, y]) = parts('.').as_deref() { return checked_date(y, m, d); }
    if let Some(&[a, b, y]) = parts('/').as_deref() {
        // Day first; month first only when it cannot be anything else, as in 12/29/2026.
        return if b > 12 { checked_date(y, a, b) } else { checked_date(y, b, a) };
    }
    // 29 Dec 2026, 29-Dec-2026, December 29, 2026
    let words: Vec<&str> = s.split([' ', '-', ',']).filter(|w| !w.is_empty()).collect();
    let &[a, b, y] = words.as_slice() else { return None };
    let month = |w: &str| (w.len() >= 3 && w.is_ascii()).then(|| crate::numfmt::MONTHS.iter().position(|m| m.eq_ignore_ascii_case(w) || m[..3].eq_ignore_ascii_case(w))).flatten().map(|m| m as i64 + 1);
    let num = |w: &str| if w.len() <= 4 { w.parse::<u16>().ok().map(i64::from) } else { None };
    let (m, d) = month(b).map(|m| (m, a)).or(month(a).map(|m| (m, b)))?;
    checked_date(num(y).filter(|_| y.len() == 4)?, m, num(d)?)
}
/// 14:30, 14:30:15 or 2:30 PM as a part of a day, with the format that shows it the same way.
fn parse_time(s: &str) -> Option<(f64, &'static str)> {
    let up = s.trim().to_ascii_uppercase();
    let (body, half) = match up.strip_suffix("AM") { Some(b) => (b, Some(0)), None => match up.strip_suffix("PM") { Some(b) => (b, Some(12)), None => (up.as_str(), None) } };
    let p = body.trim().split(':').map(|x| if !x.is_empty() && x.len() <= 4 { x.parse::<u16>().ok().map(i64::from) } else { None }).collect::<Option<Vec<_>>>()?;
    let (h, m, sec) = match *p.as_slice() { [h, m] => (h, m, None), [h, m, s] => (h, m, Some(s)), _ => return None };
    if m > 59 || sec.is_some_and(|s| s > 59) { return None; }
    let h = match half { Some(add) => { if !(1..=12).contains(&h) { return None; } h % 12 + add } None => h };
    let code = match (half.is_some(), sec.is_some()) { (true, false) => "h:mm AM/PM", (true, true) => "h:mm:ss AM/PM", (false, _) if h > 23 => "[h]:mm:ss", (false, true) => "hh:mm:ss", _ => "hh:mm" };
    Some(((h * 3600 + m * 60 + sec.unwrap_or(0)) as f64 / 86_400.0, code))
}

fn parse_plain_number(s: &str) -> Option<f64> {
    let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
    if !digits.starts_with(|c: char| c.is_ascii_digit() || c == '.') { return None; }
    if !digits.bytes().all(|b| b.is_ascii_digit() || b".,eE+-".contains(&b)) { return None; }
    if digits.contains(',') {
        let whole = digits.split('.').next()?;
        let mut groups = whole.split(',');
        let first = groups.next()?;
        if first.is_empty() || first.len() > 3 || !groups.all(|g| g.len() == 3) { return None; }
        if digits[whole.len()..].contains(',') { return None; }
    }
    s.replace(',', "").parse().ok().filter(|n: &f64| n.is_finite())
}

/// Splits "€12", "12 €" or "12 lei" into the number and its symbol.
fn split_currency(s: &str) -> Option<(&str, &'static str)> {
    ["$", "€", "£", "lei"].into_iter().find_map(|sym| {
        if sym != "lei" { if let Some(rest) = s.strip_prefix(sym) { return Some((rest, sym)); } }
        s.strip_suffix(sym).filter(|_| sym != "$").map(|rest| (rest.trim_end(), sym))
    })
}
pub fn typed_symbol(s: &str) -> Option<String> {
    let s = s.trim();
    split_currency(s.strip_prefix('-').unwrap_or(s)).map(|x| x.1).filter(|x| *x != "$").map(String::from)
}

/// A typed number, the kind of format it implies and, for times, the format code.
pub fn parse_typed(s: &str) -> Option<(f64, NumFmt, Option<&'static str>)> {
    let s = s.trim();
    // Words are by far the most common text; none of them starts like a number.
    if !s.starts_with(|c: char| c.is_ascii_digit() || "+-.$€£".contains(c)) && !(s.ends_with(|c: char| c.is_ascii_digit()) && s.len() < 20) { return None; }
    if let Some(n) = parse_plain_number(s) {
        return Some((n, if s.contains(',') { NumFmt::Number } else { NumFmt::General }, None));
    }
    if let Some(p) = s.strip_suffix('%') {
        return parse_plain_number(p.trim_end()).map(|n| (n / 100.0, NumFmt::Percent, None));
    }
    let (sign, body) = s.strip_prefix('-').map_or((1.0, s), |b| (-1.0, b));
    if let Some((p, _)) = split_currency(body) {
        return parse_plain_number(p).filter(|_| !p.starts_with(['-', '+'])).map(|n| (sign * n, NumFmt::Currency, None));
    }
    if let Some(n) = parse_date(s) { return Some((n, NumFmt::Date, None)); }
    if let Some((n, code)) = parse_time(s) { return Some((n, NumFmt::Custom, Some(code))); }
    // 2026-12-29 14:30
    let (d, t) = s.split_once(' ')?;
    let (d, (t, code)) = (parse_date(d)?, parse_time(t)?);
    (t < 1.0).then_some((d + t, NumFmt::Custom, Some(if code.contains("ss") { "yyyy-mm-dd hh:mm:ss" } else { "yyyy-mm-dd hh:mm" })))
}
/// Reads a number the way a person types it: 1,234.5  50%  $12  2026-12-29  29.12.2026
pub fn parse_number(s: &str) -> Option<(f64, NumFmt)> { parse_typed(s).map(|x| (x.0, x.1)) }

/// Turns typed text (not a formula) into a value and the number format it implies.
pub fn parse_literal(input: &str) -> (Value, NumFmt, Option<&'static str>) {
    let plain = |v| (v, NumFmt::General, None);
    if input.is_empty() { return plain(Value::Empty); }
    if let Some(text) = input.strip_prefix('\'') { return plain(Value::Text(text.into())); }
    let t = input.trim();
    if t.eq_ignore_ascii_case("true") { return plain(Value::Bool(true)); }
    if t.eq_ignore_ascii_case("false") { return plain(Value::Bool(false)); }
    if t.starts_with('#') { if let Some(e) = ErrorKind::ALL.into_iter().find(|e| e.as_str() == t) { return plain(Value::Err(e)); } }
    match parse_typed(t) {
        Some((n, f, code)) => (Value::Num(n), f, code),
        None => plain(Value::Text(input.into())),
    }
}

/// The text to show in the editor so that typing it back gives the same value.
pub fn literal_input(v: &Value, f: &Format) -> String {
    match v {
        Value::Empty => String::new(),
        Value::Num(n) => {
            if f.is_date() && *n >= 0.0 {
                let secs = (n.fract() * 86_400.0).round() as i64;
                let time = if secs % 60 == 0 { format!("{:02}:{:02}", secs / 3600, secs / 60 % 60) } else { format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) };
                let whole = (n.fract() * 86_400.0 - secs as f64).abs() < 1e-3 && secs < 86_400;
                if *n < 1.0 && f.num != NumFmt::Date && whole { return time; }
                if let Some((y, m, d)) = serial_to_date(*n).filter(|x| x.0 >= 1900 && whole && (secs == 0 || f.num == NumFmt::Custom)) {
                    return if secs == 0 { format!("{y:04}-{m:02}-{d:02}") } else { format!("{y:04}-{m:02}-{d:02} {time}") };
                }
            }
            full_number(*n)
        }
        Value::Bool(b) => bool_str(*b).into(),
        Value::Err(e) => e.as_str().into(),
        Value::Text(s) => {
            let safe = !s.starts_with('=') && parse_literal(s).0 == *v;
            if safe { s.clone() } else { format!("'{s}") }
        }
    }
}

pub fn bool_str(b: bool) -> &'static str { if b { "TRUE" } else { "FALSE" } }

pub fn full_number(n: f64) -> String {
    let a = n.abs();
    if a != 0.0 && !(1e-9..1e15).contains(&a) { format!("{n:e}") } else { format!("{n}") }
}

/// A number as shown in a cell without a format, at 10 significant digits.
pub fn general_number(n: f64) -> String {
    let a = n.abs();
    if a == 0.0 { return "0".into(); }
    let trim = |s: String| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if !(1e-5..1e11).contains(&a) {
        let s = format!("{n:.5e}");
        let (m, e) = s.split_once('e').unwrap();
        let e: i32 = e.parse().unwrap();
        return format!("{}E{}{:02}", trim(m.into()), if e < 0 { '-' } else { '+' }, e.abs());
    }
    let places = (9 - a.log10().floor() as i32).max(0) as usize;
    trim(format!("{n:.places$}"))
}

fn grouped(n: f64, places: usize) -> String {
    let s = crate::numfmt::fixed(n, places);
    let (whole, frac) = s.split_once('.').map_or((s.as_str(), None), |(w, f)| (w, Some(f)));
    let mut out = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 { out.push(','); }
        out.push(ch);
    }
    if let Some(f) = frac { out.push('.'); out.push_str(f); }
    out
}

/// Symbols made of letters, such as "lei", follow the amount.
pub fn symbol_after(sym: &str) -> bool { sym.starts_with(char::is_alphabetic) }

pub fn display(v: &Value, f: &Format) -> String {
    if f.num == NumFmt::Custom { return crate::numfmt::apply(f.code.as_deref().unwrap_or("General"), v).0.replace(crate::numfmt::STRETCH, ""); }
    let n = match v {
        Value::Empty => return String::new(),
        Value::Text(s) => return s.clone(),
        Value::Bool(b) => return bool_str(*b).into(),
        Value::Err(e) => return e.as_str().into(),
        Value::Num(n) => *n,
    };
    let places = f.decimals.map_or(2, usize::from);
    let signed = |body: String| {
        let zero = !body.bytes().any(|b| (b'1'..=b'9').contains(&b));
        if n < 0.0 && !zero { format!("-{body}") } else { body }
    };
    match f.num {
        NumFmt::General => match f.decimals {
            Some(p) => signed(crate::numfmt::fixed(n, p as usize)),
            None => general_number(n),
        },
        NumFmt::Number => signed(grouped(n, places)),
        NumFmt::Currency => {
            let sym = f.symbol.as_deref().unwrap_or("$");
            let amount = grouped(n, places);
            signed(if symbol_after(sym) { format!("{amount} {sym}") } else { format!("{sym}{amount}") })
        }
        NumFmt::Percent => signed(crate::numfmt::fixed(n * 100.0, f.decimals.map_or(0, usize::from)) + "%"),
        NumFmt::Custom => general_number(n),
        NumFmt::Date => match serial_to_date(n) {
            Some((y, m, d)) => {
                let mins = (n.fract() * 1440.0).round() as i64;
                if mins == 0 { format!("{y:04}-{m:02}-{d:02}") }
                else { format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", mins / 60, mins % 60) }
            }
            None => general_number(n),
        },
    }
}
