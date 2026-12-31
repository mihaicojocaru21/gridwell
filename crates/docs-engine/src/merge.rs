//! Lists of recipients for a mail merge: the first sheet of a workbook, or a file with separated values.
//!
//! JSON: {head: [names], rows: [[cells]]}. A cell is text, or {d: "2026-12-30T14:05"} for a date.
use crate::{main_part, props::num, related};
use ooxml::{Package, Xml};
use serde_json::{json, Value};

pub fn recipients(bytes: Vec<u8>) -> Result<Value, String> {
    let rows = if bytes.starts_with(b"PK") { sheet(&Package::from_bytes(bytes)?)? } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) { return Err("This is an old Excel file or it has a password. Save it as .xlsx and choose it again.".into()) } else { separated(&decode(&bytes)) };
    let blank = |r: &Vec<Value>| r.iter().all(|c| c.as_str().is_some_and(|s| s.trim().is_empty()));
    let mut rows = rows.into_iter().filter(|r| !blank(r));
    let mut head: Vec<String> = rows.next().ok_or("The list is empty. Its first row has to hold the names of the columns.")?.iter().map(|c| c.as_str().or(c["d"].as_str()).unwrap_or("").trim().to_string()).collect();
    let mut rows: Vec<Vec<Value>> = rows.collect();
    let wide = rows.iter().map(|r| r.iter().rposition(|c| c != "").map_or(0, |n| n + 1)).max().unwrap_or(0).max(head.iter().rposition(|h| !h.is_empty()).map_or(0, |n| n + 1));
    head.resize(wide, String::new());
    for i in 0..wide {
        if head[i].is_empty() { head[i] = format!("F{}", i + 1); }
        let (name, mut n) = (head[i].clone(), 1);
        while head[..i].iter().any(|h| h.to_lowercase() == head[i].to_lowercase()) { head[i] = format!("{name}{n}"); n += 1; }
    }
    for r in &mut rows { r.resize(wide, "".into()); }
    Ok(json!({ "head": head, "rows": rows }))
}

fn decode(b: &[u8]) -> String {
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) { return String::from_utf8_lossy(r).into(); }
    for (mark, big) in [([0xFF, 0xFE], false), ([0xFE, 0xFF], true)] {
        if let Some(r) = b.strip_prefix(&mark) { return String::from_utf16_lossy(&r.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect::<Vec<_>>()); }
    }
    // What is not UTF-8 is taken as Windows text, as Excel saves it in Western Europe.
    const HIGH: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    std::str::from_utf8(b).map(String::from).unwrap_or_else(|_| b.iter().map(|&c| if (0x80..0xA0).contains(&c) { HIGH.chars().nth(c as usize - 0x80).unwrap_or(' ') } else { c as char }).collect())
}
fn separated(t: &str) -> Vec<Vec<Value>> {
    let mut quoted = false;
    let first: String = t.chars().take_while(|&c| { if c == '"' { quoted = !quoted; } quoted || c != '\n' && c != '\r' }).collect();
    let count = |s: char| { let mut q = false; first.chars().filter(|&c| { if c == '"' { q = !q; } !q && c == s }).count() };
    let sep = [',', ';', '\t'].into_iter().rev().max_by_key(|&s| count(s)).unwrap_or(',');
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], Vec::<Value>::new(), String::new(), false);
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted { if c != '"' { cell.push(c); } else if chars.peek() == Some(&'"') { cell.push('"'); chars.next(); } else { quoted = false; } continue; }
        match c {
            '"' if cell.is_empty() => quoted = true,
            '\r' | '\n' => { if c == '\r' && chars.peek() == Some(&'\n') { chars.next(); } row.push(std::mem::take(&mut cell).into()); rows.push(std::mem::take(&mut row)); }
            c if c == sep => row.push(std::mem::take(&mut cell).into()),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell.into()); rows.push(row); }
    for r in &mut rows { for c in r.iter_mut() { if let Some(s) = c.as_str().filter(|s| s.contains('\r')) { *c = s.replace("\r\n", "\n").into(); } } }
    rows
}

fn sheet(p: &Package) -> Result<Vec<Vec<Value>>, String> {
    let main = main_part(p)?;
    let book = p.xml(&main).ok_or("This file is not a workbook.")??;
    let first = book.get("sheets").and_then(|s| s.elements().find(|s| s.attr("state").is_none_or(|v| v == "visible"))).ok_or("Choose an Excel workbook (.xlsx) or a .csv file.")?;
    let id = first.attrs.iter().find(|a| a.0.ends_with(":id")).map(|a| a.1.as_str());
    let part = p.rels(&main).into_iter().find(|r| Some(r.id.as_str()) == id).ok_or("The first sheet of this workbook is missing.")?.target;
    let x = p.xml(&part).ok_or("The first sheet of this workbook is missing.")??;
    let text = |x: &Xml| -> String { x.elements().map(|e| match e.name.as_str() { "t" => e.content(), "r" => e.get("t").map(Xml::content).unwrap_or_default(), _ => String::new() }).collect() };
    let load = |kind: &str| related(p, &main, kind).and_then(|n| p.xml(&n)).and_then(Result::ok);
    let shared: Vec<String> = load("/sharedStrings").map(|s| s.all("si").map(text).collect()).unwrap_or_default();
    let dates: Vec<bool> = load("/styles").map(|s| {
        let own: Vec<(&str, bool)> = s.get("numFmts").into_iter().flat_map(|f| f.all("numFmt")).map(|f| (f.attr("numFmtId").unwrap_or(""), is_date(f.attr("formatCode").unwrap_or("")))).collect();
        s.get("cellXfs").into_iter().flat_map(|c| c.all("xf")).map(|c| { let id = c.attr("numFmtId").unwrap_or("0"); own.iter().find(|o| o.0 == id).map_or_else(|| matches!(id.parse::<u32>(), Ok(14..=22 | 27..=36 | 45..=47 | 50..=58)), |o| o.1) }).collect()
    }).unwrap_or_default();
    let from1904 = book.get("workbookPr").is_some_and(|w| matches!(w.attr("date1904"), Some("1" | "true")));
    let mut out = vec![];
    for r in x.get("sheetData").into_iter().flat_map(|d| d.all("row")) {
        let mut row: Vec<Value> = vec![];
        for c in r.all("c") {
            let at = c.attr("r").map_or(row.len(), |r| r.bytes().take_while(u8::is_ascii_alphabetic).fold(0usize, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1).wrapping_sub(1));
            if at > 16383 { continue; }
            let v = c.get("v").map(Xml::content).unwrap_or_default();
            let value: Value = match c.attr("t").unwrap_or("n") {
                "s" => v.parse::<usize>().ok().and_then(|n| shared.get(n).cloned()).unwrap_or_default().into(),
                "inlineStr" => c.get("is").map(text).unwrap_or_default().into(),
                "b" => (if v == "1" { "True" } else { "False" }).into(),
                "e" => "".into(),
                "n" => match num(Some(&v)) {
                    Some(n) if c.attr("s").and_then(|s| s.parse::<usize>().ok()).and_then(|s| dates.get(s)).copied().unwrap_or(false) => json!({ "d": date(n + if from1904 { 1462.0 } else { 0.0 }) }),
                    // Excel shows fifteen digits, so 0.1+0.2 does not come out as 0.30000000000000004.
                    Some(n) => format!("{n:.14e}").parse::<f64>().unwrap_or(n).to_string().into(),
                    None => "".into(),
                },
                _ => v.into(),
            };
            if row.len() <= at { row.resize(at + 1, "".into()); }
            row[at] = value;
        }
        out.push(row);
    }
    Ok(out)
}
fn is_date(code: &str) -> bool {
    let (mut quoted, mut skip, mut inside) = (false, false, false);
    code.chars().any(|c| {
        if skip { skip = false; return false; }
        match c { '"' => quoted = !quoted, '\\' | '_' | '*' => skip = true, '[' => inside = true, ']' => inside = false, 'd' | 'D' | 'm' | 'M' | 'y' | 'Y' | 'h' | 'H' | 's' | 'S' if !quoted && !inside => return true, _ => {} }
        false
    })
}
fn date(n: f64) -> String {
    let secs = (n * 86400.0).round() as i64;
    let (day, s) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // Days since 1970, then the date by the usual civil calendar sum. Excel counts a 29 February 1900 that never was.
    let z = day - 25569 + i64::from(day < 60) + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let time = if s == 0 { String::new() } else { format!("T{:02}:{:02}", s / 3600, s / 60 % 60) };
    format!("{y:04}-{m:02}-{:02}{time}", doy - (153 * mp + 2) / 5 + 1)
}

/// A finished merge no longer belongs to a list of recipients.
pub fn detach(p: &mut Package) -> Result<(), String> {
    let main = main_part(p)?;
    let Some(part) = related(p, &main, "/settings") else { return Ok(()) };
    let Some(x) = p.xml(&part) else { return Ok(()) };
    let mut x = x?;
    if x.get("w:mailMerge").is_none() { return Ok(()); }
    x.remove("w:mailMerge");
    p.set_xml(&part, &x);
    let kept: Vec<_> = p.rels(&part).into_iter().filter(|r| !r.kind.contains("/mailMerge") && !r.kind.ends_with("/recipientData")).collect();
    p.set_rels(&part, &kept);
    Ok(())
}
