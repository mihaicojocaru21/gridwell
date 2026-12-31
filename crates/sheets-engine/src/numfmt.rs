//! Number format codes such as `#,##0.00;[Red]-0` or `d mmm yyyy hh:mm`, as Excel writes them.
use crate::value::{bool_str, general_number, serial_to_date, Value};

/// Marks where a `*` in the code stretches: the text before it goes to the left edge of the cell.
pub const STRETCH: char = '\u{1f}';

pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

#[derive(Clone, Debug, PartialEq)]
enum T { Lit(String), Digit(char), Point, Comma, Percent, Exp(bool), Slash, Date(char, usize), Clock(String), Elapsed(char, usize), At, General, Stretch }

/// Rounds the digits a person sees, half away from zero: 2.5 is "3" and 1.005 to two places is "1.01".
pub fn fixed(n: f64, places: usize) -> String {
    let n = n.abs();
    let scaled = n * 10f64.powi(places as i32);
    if !(scaled < 1e15) { return format!("{n:.places$}"); }
    let digits = format!("{:.0}", format!("{scaled:.14e}").parse::<f64>().unwrap_or(scaled).round());
    if places == 0 { return digits; }
    let digits = format!("{digits:0>width$}", width = places + 1);
    format!("{}.{}", &digits[..digits.len() - places], &digits[digits.len() - places..])
}

fn sections(code: &str) -> Vec<String> {
    let (mut out, mut quoted, mut it) = (vec![String::new()], false, code.chars());
    while let Some(c) = it.next() {
        match c {
            '"' => { quoted = !quoted; out.last_mut().unwrap().push(c); }
            '\\' | '_' | '*' if !quoted => { out.last_mut().unwrap().push(c); if let Some(n) = it.next() { out.last_mut().unwrap().push(n); } }
            ';' if !quoted => out.push(String::new()),
            _ => out.last_mut().unwrap().push(c),
        }
    }
    out
}

struct Section { toks: Vec<T>, color: Option<&'static str>, cond: Option<(String, f64)> }

fn read(s: &str) -> Section {
    let mut out = Section { toks: vec![], color: None, cond: None };
    let c: Vec<char> = s.chars().collect();
    let lit = |out: &mut Vec<T>, s: &str| if let Some(T::Lit(l)) = out.last_mut() { l.push_str(s) } else { out.push(T::Lit(s.into())) };
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let low = ch.to_ascii_lowercase();
        let rest: String = c[i..].iter().take(7).collect::<String>().to_ascii_lowercase();
        match ch {
            '"' => { let e = c[i + 1..].iter().position(|x| *x == '"').map_or(c.len(), |p| i + 1 + p); lit(&mut out.toks, &c[i + 1..e].iter().collect::<String>()); i = e; }
            '\\' => { i += 1; if let Some(x) = c.get(i) { lit(&mut out.toks, &x.to_string()); } }
            '_' => { i += 1; lit(&mut out.toks, " "); }
            '*' => { i += 1; out.toks.push(T::Stretch); }
            '[' => {
                let e = c[i..].iter().position(|x| *x == ']').map_or(c.len(), |p| i + p);
                let inner: String = c[i + 1..e].iter().collect();
                let l = inner.to_ascii_lowercase();
                if let Some(sym) = inner.strip_prefix('$') { lit(&mut out.toks, sym.split('-').next().unwrap_or("")); }
                else if !l.is_empty() && l.chars().all(|x| x == 'h' || x == 'm' || x == 's') { out.toks.push(T::Elapsed(l.chars().next().unwrap(), l.len())); }
                else if inner.starts_with(['<', '>', '=']) {
                    let p = inner.find(|x: char| !"<>=".contains(x)).unwrap_or(inner.len());
                    out.cond = inner[p..].trim().parse().ok().map(|n| (inner[..p].to_string(), n));
                } else {
                    out.color = [("red", "C00000"), ("blue", "1F4FBF"), ("green", "1E7B34"), ("black", "000000"), ("white", "FFFFFF"), ("yellow", "9C7A00"), ("magenta", "A3205F"), ("cyan", "0B7285")]
                        .into_iter().find(|x| x.0 == l).map(|x| x.1);
                }
                i = e;
            }
            '0' | '#' | '?' => out.toks.push(T::Digit(ch)),
            '.' => out.toks.push(T::Point),
            ',' => out.toks.push(T::Comma),
            '%' => out.toks.push(T::Percent),
            '/' => out.toks.push(T::Slash),
            '@' => out.toks.push(T::At),
            _ if rest.starts_with("general") => { out.toks.push(T::General); i += 6; }
            _ if rest.starts_with("am/pm") => { out.toks.push(T::Clock("AM/PM".into())); i += 4; }
            _ if rest.starts_with("a/p") => { out.toks.push(T::Clock("A/P".into())); i += 2; }
            'e' | 'E' if matches!(c.get(i + 1), Some('+' | '-')) => { out.toks.push(T::Exp(c[i + 1] == '+')); i += 1; }
            _ if "ymdhs".contains(low) => { let n = c[i..].iter().take_while(|x| x.eq_ignore_ascii_case(&ch)).count(); out.toks.push(T::Date(low, n)); i += n - 1; }
            _ => lit(&mut out.toks, &ch.to_string()),
        }
        i += 1;
    }
    out
}

fn has_date(t: &[T]) -> bool { t.iter().any(|t| matches!(t, T::Date(..) | T::Elapsed(..) | T::Clock(_))) }
/// Whether numbers in this format are days (and times).
pub fn is_date(code: &str) -> bool { has_date(&read(&sections(code)[0]).toks) }

/// The text for a value, and the colour if the format asks for one.
pub fn apply(code: &str, v: &Value) -> (String, Option<&'static str>) {
    let parts: Vec<Section> = sections(code).iter().map(|s| read(s)).collect();
    let text = |s: &str, p: Option<&Section>| match p {
        Some(p) if p.toks.contains(&T::At) || parts.len() > 3 => (p.toks.iter().map(|t| match t { T::Lit(l) => l.clone(), T::At => s.into(), T::Stretch => STRETCH.into(), _ => String::new() }).collect(), p.color),
        _ => (s.to_string(), None),
    };
    let n = match v {
        Value::Empty => return (String::new(), None),
        Value::Num(n) => *n,
        Value::Text(s) => return text(s, if parts.len() > 3 { parts.get(3) } else { parts.last() }),
        Value::Bool(b) => return (bool_str(*b).into(), None),
        Value::Err(e) => return (e.as_str().into(), None),
    };
    let holds = |(op, x): &(String, f64)| match op.as_str() { "<" => n < *x, "<=" => n <= *x, ">" => n > *x, ">=" => n >= *x, "<>" => n != *x, _ => n == *x };
    let numeric = parts.len().min(3);
    let (p, own_sign) = if parts.iter().any(|p| p.cond.is_some()) {
        let p = parts[..numeric].iter().find(|p| p.cond.as_ref().is_some_and(holds)).or(parts[..numeric].iter().find(|p| p.cond.is_none())).unwrap_or(&parts[0]);
        (p, false)
    } else if n < 0.0 && numeric > 1 { (&parts[1], true) } else if n == 0.0 && numeric > 2 { (&parts[2], true) } else { (&parts[0], false) };
    if p.toks.len() == 1 && p.toks[0] == T::At || p.toks.is_empty() && parts.len() == 1 { return (general_number(n), p.color); }
    let mut s = if has_date(&p.toks) { dates(&p.toks, n) } else { number(&p.toks, n.abs()) };
    let shows = s.bytes().any(|b| (b'1'..=b'9').contains(&b));
    if n < 0.0 && !own_sign && !has_date(&p.toks) && shows { s.insert(0, '-'); }
    // A small negative that rounds to nothing is shown as zero, not as minus zero.
    (s, p.color)
}

fn number(t: &[T], n: f64) -> String {
    let digit = |t: &T| matches!(t, T::Digit(_));
    if let Some(p) = t.iter().position(|t| *t == T::Slash) { if t[..p].iter().any(digit) { return fraction(t, p, n); } }
    let exp = t.iter().position(|t| matches!(t, T::Exp(_)));
    let main = &t[..exp.unwrap_or(t.len())];
    let point = main.iter().position(|t| *t == T::Point);
    let (int, dec) = (&main[..point.unwrap_or(main.len())], point.map_or(&[][..], |p| &main[p + 1..]));
    let last = main.iter().rposition(digit);
    let mut n = n * 100f64.powi(t.iter().filter(|t| **t == T::Percent).count() as i32);
    // Commas after the last digit divide by a thousand each.
    let scale = last.map_or(0, |l| main[l + 1..].iter().take_while(|t| **t == T::Comma).count());
    n /= 1000f64.powi(scale as i32);
    let first = int.iter().position(digit).unwrap_or(0);
    let int_last = int.iter().rposition(digit).unwrap_or(0);
    let group = int.get(first..=int_last).is_some_and(|x| x.contains(&T::Comma));
    let places = dec.iter().filter(|t| digit(t)).count();
    let holders = int.iter().filter(|t| digit(t)).count();
    let mut e = 0i32;
    if exp.is_some() && n > 0.0 {
        let width = holders.max(1) as i32;
        e = n.log10().floor() as i32;
        e = if width > 1 { e.div_euclid(width) * width } else { e };
        n /= 10f64.powi(e);
        if fixed(n, places).split('.').next().unwrap_or("").len() > width as usize { n /= 10f64.powi(width); e += width; }
    }
    let s = fixed(n, places);
    let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
    let whole = whole.trim_start_matches('0');
    // Right to left, so that text inside the number (as in 000-00-0000) stays in its place.
    let mut left: Vec<char> = whole.chars().collect();
    let (mut out, mut seen, mut done): (Vec<char>, usize, usize) = (vec![], 0, 0);
    for x in int.iter().rev() {
        match x {
            T::Digit(h) => {
                done += 1;
                loop {
                    let c = left.pop().or(match h { '0' => Some('0'), '?' => Some(' '), _ => None });
                    let Some(c) = c else { break };
                    if group && seen > 0 && seen % 3 == 0 && c != ' ' { out.push(','); }
                    out.push(c);
                    seen += 1;
                    if done < holders || left.is_empty() { break; }
                }
            }
            T::Lit(l) => out.extend(l.chars().rev()),
            T::Percent => out.push('%'),
            T::Stretch => out.push(STRETCH),
            T::General => out.extend(general_number(n).chars().rev()),
            _ => {}
        }
    }
    let mut text: String = out.into_iter().rev().collect();
    if holders == 0 && point.is_some() && !whole.is_empty() { text.push_str(whole); }
    if point.is_some() { text.push('.'); }
    let mut f = frac.chars();
    let holders: Vec<char> = dec.iter().filter_map(|t| if let T::Digit(c) = t { Some(*c) } else { None }).collect();
    let need = frac.trim_end_matches('0').len();
    let mut i = 0;
    for x in dec {
        match x {
            T::Digit(_) => {
                let c = f.next().unwrap_or('0');
                if i < need || holders[i..].contains(&'0') { text.push(c); } else if holders[i] == '?' { text.push(' '); }
                i += 1;
            }
            T::Lit(l) => text.push_str(l),
            T::Percent => text.push('%'),
            T::Stretch => text.push(STRETCH),
            _ => {}
        }
    }
    if let Some(p) = exp {
        let width = t[p..].iter().filter(|t| digit(t)).count();
        let plus = matches!(t[p], T::Exp(true));
        text += &format!("E{}{:0width$}", if e < 0 { "-" } else if plus { "+" } else { "" }, e.abs());
        for x in &t[p + 1..] { if let T::Lit(l) = x { text.push_str(l); } }
    }
    text
}

fn fraction(t: &[T], slash: usize, n: f64) -> String {
    // "# ?/?" has a whole part; "?/?" does not.
    let before: Vec<usize> = t[..slash].iter().enumerate().filter(|(_, t)| matches!(t, T::Digit(_))).map(|x| x.0).collect();
    let mixed = before.windows(2).any(|w| w[1] != w[0] + 1);
    let fixed_den: String = t[slash + 1..].iter().map_while(|t| match t { T::Digit(c) => Some(*c), T::Lit(l) => l.chars().next(), _ => None }).filter(char::is_ascii_digit).collect();
    let width = t[slash + 1..].iter().take_while(|t| matches!(t, T::Digit(_))).count().clamp(1, 3);
    let whole = if mixed { n.floor() } else { 0.0 };
    let part = n - whole;
    let (num, den) = match fixed_den.parse::<u32>() {
        Ok(d) if d > 0 => ((part * f64::from(d)).round() as u64, u64::from(d)),
        _ => {
            let mut best = (part.round() as u64, 1u64, (part - part.round()).abs());
            for d in 2..10u64.pow(width as u32) { let k = (part * d as f64).round(); let e = (part - k / d as f64).abs(); if e < best.2 - 1e-12 { best = (k as u64, d, e); } }
            (best.0, best.1)
        }
    };
    if mixed {
        if num == 0 { return format!("{whole}"); }
        if num == den { return format!("{}", whole + 1.0); }
        return if whole == 0.0 { format!("{num}/{den}") } else { format!("{whole} {num}/{den}") };
    }
    format!("{num}/{den}")
}

fn dates(t: &[T], n: f64) -> String {
    // The smallest unit shown decides the rounding, so 09:59:59.9 never reads 09:59:60.
    let sub = t.iter().position(|t| *t == T::Point).map_or(0, |p| t[p + 1..].iter().take_while(|t| matches!(t, T::Digit(_))).count());
    let unit = 86_400.0 * 10f64.powi(sub as i32);
    let ticks = (n * unit).round();
    let day = (ticks / unit).floor();
    let Some((y, m, d)) = serial_to_date(day) else { return "########".into() };
    let secs_f = (ticks - day * unit) / 10f64.powi(sub as i32);
    let secs = secs_f.floor() as i64;
    let (h, mi, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let half = t.iter().any(|t| matches!(t, T::Clock(_)));
    let pad = |v: i64, w: usize| if w > 1 { format!("{v:02}") } else { v.to_string() };
    let mut out = String::new();
    let marks: Vec<(usize, char)> = t.iter().enumerate().filter_map(|(i, t)| match t { T::Date(c, _) | T::Elapsed(c, _) => Some((i, *c)), _ => None }).collect();
    let mut i = 0;
    while i < t.len() {
        match &t[i] {
            T::Lit(l) => out.push_str(l),
            T::Slash => out.push('/'),
            T::Comma => out.push(','),
            T::Stretch => out.push(STRETCH),
            T::Point => { if sub > 0 { out += &fixed(secs_f.fract(), sub)[1..]; i += sub; } else { out.push('.'); } }
            T::Clock(c) => out.push_str(if h < 12 { c.split('/').next().unwrap() } else { c.split('/').nth(1).unwrap() }),
            T::Elapsed(c, w) => { let v = n * match c { 'h' => 24.0, 'm' => 1440.0, _ => 86_400.0 }; out += &format!("{:0w$}", (v + 1e-7).floor() as i64); }
            T::Date(c, w) => {
                let k = marks.iter().position(|x| x.0 == i).unwrap_or(0);
                let minutes = *c == 'm' && (k > 0 && marks[k - 1].1 == 'h' || marks.get(k + 1).is_some_and(|x| x.1 == 's'));
                out += &match c {
                    'y' => if *w > 2 { format!("{y:04}") } else { format!("{:02}", y % 100) },
                    'm' if minutes => pad(mi, *w),
                    'm' => match w { 1 | 2 => pad(m, *w), 3 => MONTHS[m as usize - 1][..3].into(), 5 => MONTHS[m as usize - 1][..1].into(), _ => MONTHS[m as usize - 1].into() },
                    'd' => match w { 1 | 2 => pad(d, *w), 3 => DAYS[(day - 1.0).rem_euclid(7.0) as usize][..3].into(), _ => DAYS[(day - 1.0).rem_euclid(7.0) as usize].into() },
                    'h' => pad(if half { (h + 11) % 12 + 1 } else { h }, *w),
                    _ => pad(s, *w),
                };
            }
            _ => {}
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes() {
        for (code, n, want) in [
            ("#,##0.00", 1234567.891, "1,234,567.89"), ("0", 2.5, "3"), ("0.00", 1.005, "1.01"), ("#,##0;(#,##0)", -1234.0, "(1,234)"), ("0.0%", 0.1234, "12.3%"),
            ("0.00E+00", 12345.0, "1.23E+04"), ("##0.0E+0", 12345.0, "12.3E+3"), ("# ?/?", 2.5, "2 1/2"), ("# ??/??", 0.3125, "5/16"), ("d mmm yyyy", 46385.0, "29 Dec 2026"),
            ("dddd, d mmmm yyyy", 46385.0, "Tuesday, 29 December 2026"), ("dd/mm/yy", 46385.0, "29/12/26"), ("hh:mm:ss", 0.5, "12:00:00"), ("h:mm AM/PM", 0.75, "6:00 PM"),
            ("[h]:mm", 1.5, "36:00"), ("mm:ss", 0.0423611111, "01:00"), ("000-00-0000", 123456789.0, "123-45-6789"), ("0.0,,\"M\"", 12_345_678.0, "12.3M"), ("+0;-0;0", 5.0, "+5"),
            ("[>=1000]#,##0,\"k\";0", 12000.0, "12k"), ("[>=1000]#,##0,\"k\";0", 12.0, "12"), ("0.##", 1.5, "1.5"), ("0.00", -0.001, "0.00"), ("\"Total: \"0", -3.0, "-Total: 3"), ("General\" kg\"", 2.5, "2.5 kg"),
            ("_-\"€\"* #,##0.00_-", 5.0, " €\u{1f}5.00 "), ("#", 0.0, ""), (";;;", 5.0, ""),
        ] { assert_eq!(apply(code, &Value::Num(n)).0, want, "{code}"); }
        assert_eq!(apply("0;0;0;\"<\"@\">\"", &Value::Text("a".into())).0, "<a>");
    }
}
