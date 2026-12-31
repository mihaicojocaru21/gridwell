//! Copied cells in the forms other programs understand: Excel's own XML, web tables, and Gridwell's cells for another window.
use crate::value::{self, date_to_serial, Align, ErrorKind, Format, Line, LineStyle, VAlign, Value};
use crate::workbook::{Cell, Clip, Rect, MAX_COLS, MAX_ROWS};
use crate::xlsx::{code_format, write_code};
use ooxml::Xml;
use std::collections::BTreeMap;

/// The names Excel uses in place of some number formats.
const NAMED: [(&str, &str); 14] = [
    ("General Number", "General"), ("General Date", "yyyy\\-mm\\-dd\\ hh:mm"), ("Long Date", "yyyy\\-mm\\-dd"), ("Medium Date", "d\\-mmm\\-yy"), ("Short Date", "yyyy\\-mm\\-dd"),
    ("Long Time", "h:mm:ss"), ("Medium Time", "h:mm AM/PM"), ("Short Time", "hh:mm"), ("Currency", "\"$\"#,##0.00"), ("Euro Currency", "#,##0.00\\ \"€\""),
    ("Fixed", "0.00"), ("Standard", "#,##0.00"), ("Percent", "0.00%"), ("Scientific", "0.00E+00"),
];
const STYLES: [(LineStyle, &str, &str); 7] = [
    (LineStyle::Thin, "Continuous", "1"), (LineStyle::Medium, "Continuous", "2"), (LineStyle::Thick, "Continuous", "3"), (LineStyle::Hair, "Continuous", "0"),
    (LineStyle::Dashed, "Dash", "1"), (LineStyle::Dotted, "Dot", "1"), (LineStyle::Double, "Double", "3"),
];
const SIDES: [&str; 4] = ["Top", "Right", "Bottom", "Left"];

fn local(x: &Xml) -> &str { x.name.rsplit(':').next().unwrap_or_default() }
fn attr<'a>(x: &'a Xml, k: &str) -> Option<&'a str> { x.attrs.iter().find(|a| a.0.rsplit(':').next() == Some(k)).map(|a| a.1.as_str()) }
fn kids<'a>(x: &'a Xml, k: &'a str) -> impl Iterator<Item = &'a Xml> { x.elements().filter(move |e| local(e) == k) }
fn kid<'a>(x: &'a Xml, k: &'a str) -> Option<&'a Xml> { kids(x, k).next() }
fn color(x: &Xml) -> Option<String> { attr(x, "Color").and_then(|c| c.strip_prefix('#')).filter(|c| c.len() == 6).map(str::to_uppercase) }

fn read_style(x: &Xml, base: &Format) -> Format {
    let mut f = base.clone();
    if let Some(code) = kid(x, "NumberFormat").map(|n| attr(n, "Format").unwrap_or("General")) {
        let code = NAMED.iter().find(|n| n.0 == code).map_or(code, |n| n.1);
        let n = code_format(code);
        (f.num, f.decimals, f.symbol, f.code) = (n.num, n.decimals, n.symbol, n.code);
    }
    if let Some(a) = kid(x, "Alignment") {
        f.align = match attr(a, "Horizontal") { Some("Left") => Some(Align::Left), Some("Center" | "CenterAcrossSelection") => Some(Align::Center), Some("Right") => Some(Align::Right), _ => None };
        f.valign = match attr(a, "Vertical") { Some("Top") => Some(VAlign::Top), Some("Center") => Some(VAlign::Middle), _ => None };
        f.wrap = attr(a, "WrapText") == Some("1");
        f.indent = attr(a, "Indent").and_then(|i| i.parse().ok()).unwrap_or(0).min(15);
    }
    if let Some(t) = kid(x, "Font") {
        let on = |k| attr(t, k) == Some("1");
        (f.bold, f.italic, f.strike) = (on("Bold"), on("Italic"), on("StrikeThrough"));
        f.underline = attr(t, "Underline").is_some_and(|u| u != "None");
        f.font = attr(t, "FontName").filter(|n| !["Calibri", "Aptos Narrow"].contains(n)).map(String::from);
        f.size = attr(t, "Size").and_then(|s| s.parse::<f64>().ok()).map(|s| (s * 10.0).round() as u16).filter(|s| *s != 110 && *s != 0);
        f.color = color(t).filter(|c| c != "000000");
    }
    if let Some(i) = kid(x, "Interior") { f.fill = color(i).filter(|_| attr(i, "Pattern") != Some("None")); }
    if let Some(b) = kid(x, "Borders") {
        (f.borders, f.lines) = (0, None);
        for e in kids(b, "Border") {
            let Some(i) = SIDES.iter().position(|s| attr(e, "Position") == Some(s)) else { continue };
            let (kind, weight) = (attr(e, "LineStyle").unwrap_or("None"), attr(e, "Weight").unwrap_or("0"));
            if kind == "None" { continue; }
            let style = match kind { "Continuous" => STYLES[..4].iter().find(|s| s.2 == weight).map_or(LineStyle::Thin, |s| s.0), "Dot" | "DashDotDot" => LineStyle::Dotted, "Double" => LineStyle::Double, _ => LineStyle::Dashed };
            f.borders |= 1 << i;
            let line = Line { style, color: color(e).filter(|c| c != "000000") };
            if line != Line::default() { f.lines.get_or_insert_default()[i] = line; }
        }
    }
    f
}

fn serial(s: &str) -> Option<f64> {
    let (d, t) = s.split_once('T')?;
    let n = |s: &str| s.parse::<f64>().ok();
    let d: Vec<f64> = d.split('-').map(n).collect::<Option<_>>()?;
    let t: Vec<f64> = t.split(':').map(n).collect::<Option<_>>()?;
    let (&[y, m, d], &[h, mi, s]) = (&d[..], &t[..]) else { return None };
    let day = date_to_serial(y as i64, m as i64, d as i64);
    // Excel writes a time without a date on its day zero.
    Some(if y < 1900.0 { 0.0 } else { day } + (h * 3600.0 + mi * 60.0 + s) / 86400.0)
}

fn literal(value: Value, fmt: Format) -> Option<Cell> {
    if value == Value::Empty && fmt == Format::default() { return None; }
    Some(Cell { input: value::literal_input(&value, &fmt), value, fmt, ..Cell::default() })
}

impl Clip {
    /// Cells copied in Excel, from its "XML Spreadsheet" form: exact values and their looks. Formulas arrive as their results.
    pub fn from_excel(xml: &[u8]) -> Option<Clip> {
        let end = xml.iter().position(|b| *b == 0).unwrap_or(xml.len());
        let x = Xml::parse(&xml[..end]).ok()?;
        let mut styles: BTreeMap<&str, Format> = BTreeMap::new();
        for s in kids(kid(&x, "Styles")?, "Style") {
            let base = attr(s, "Parent").or(Some("Default")).and_then(|p| styles.get(p)).cloned().unwrap_or_default();
            styles.insert(attr(s, "ID")?, read_style(s, &base));
        }
        let table = kid(kid(&x, "Worksheet")?, "Table")?;
        let size = |k, max: u32| attr(table, k).and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=max).contains(n));
        let (h, w) = (size("ExpandedRowCount", MAX_ROWS)?, size("ExpandedColumnCount", MAX_COLS)?);
        if u64::from(h) * u64::from(w) > 2_000_000 { return None; }
        let index = |e: &Xml, next: u32| attr(e, "Index").and_then(|n| n.parse::<u32>().ok()).map_or(next, |n| n.saturating_sub(1));
        let mut cells = vec![None; (h * w) as usize];
        let mut r = 0;
        for row in kids(table, "Row") {
            r = index(row, r);
            let mut c = 0;
            for e in kids(row, "Cell") {
                c = index(e, c);
                if r >= h || c >= w { break; }
                let fmt = attr(e, "StyleID").or(attr(row, "StyleID")).or(Some("Default")).and_then(|s| styles.get(s)).cloned().unwrap_or_default();
                let value = kid(e, "Data").map_or(Value::Empty, |d| {
                    let t = d.content();
                    match attr(d, "Type") {
                        Some("Number") => t.trim().parse().map_or(Value::Text(t), Value::Num),
                        Some("DateTime") => serial(t.trim()).map_or(Value::Text(t), Value::Num),
                        Some("Boolean") => Value::Bool(t.trim() == "1"),
                        Some("Error") => ErrorKind::ALL.into_iter().find(|e| e.as_str() == t.trim()).map_or(Value::Text(t), Value::Err),
                        _ => Value::Text(t.replace("\r\n", "\n")),
                    }
                });
                cells[(r * w + c) as usize] = literal(value, fmt);
                c += 1 + attr(e, "MergeAcross").and_then(|n| n.parse::<u32>().ok()).unwrap_or(0).min(w);
            }
            r += 1 + attr(row, "Span").and_then(|n| n.parse::<u32>().ok()).unwrap_or(0).min(h);
        }
        Some(Clip { sheet: 0, rect: Rect { r0: 0, c0: 0, r1: h - 1, c1: w - 1 }, rows: (0..h).collect(), cells, cut: false, text: String::new(), sparks: vec![], widths: vec![] })
    }

    /// For another Gridwell window. Formulas are kept unless they need another sheet.
    pub fn to_own(&self) -> Vec<u8> {
        let cells: Vec<Option<(&str, &Format, bool)>> = self.cells.iter().map(|c| c.as_ref().map(|c| (c.input.as_str(), &c.fmt, c.formula.is_some()))).collect();
        let lost = |i: &(&str, &Format, bool), c: &Cell| if i.2 && i.0.contains('!') { value::literal_input(&c.value, &c.fmt) } else { i.0.to_string() };
        let out: Vec<Option<(String, &Format)>> = cells.iter().zip(&self.cells).map(|(i, c)| i.as_ref().zip(c.as_ref()).map(|(i, c)| (lost(i, c), i.1))).collect();
        serde_json::to_vec(&(self.rect, &self.rows, out, &self.widths)).unwrap_or_default()
    }
    pub fn from_own(data: &[u8]) -> Option<Clip> {
        let end = data.iter().position(|b| *b == 0).unwrap_or(data.len());
        type Own = (Rect, Vec<u32>, Vec<Option<(String, Format)>>, Vec<Option<f64>>);
        let (rect, rows, cells, widths): Own = serde_json::from_slice(&data[..end]).ok()?;
        rect.check_size().ok()?;
        if rows.is_empty() || cells.len() as u64 != rows.len() as u64 * u64::from(rect.cols()) || rows.iter().any(|r| *r >= MAX_ROWS) { return None; }
        Some(Clip { sheet: 0, rect, rows, cells: cells.into_iter().map(|c| c.map(|(i, f)| Cell::from_input(&i, f))).collect(), cut: false, text: String::new(), sparks: vec![], widths })
    }

    /// A web table, as Word, mail programs and browsers paste it.
    pub fn to_html(&self) -> String {
        let mut o = String::from("<table style=\"border-collapse:collapse\">");
        for row in self.cells.chunks(self.rect.cols() as usize) {
            o.push_str("<tr>");
            for c in row {
                let Some(c) = c else { o.push_str("<td></td>"); continue };
                let f = &c.fmt;
                let mut s = format!("font-family:'{}',sans-serif;font-size:{}pt;", f.font.as_deref().unwrap_or("Calibri").replace(['\'', '"', ';', '<', '&'], ""), f64::from(f.size.unwrap_or(110)) / 10.0);
                if f.bold { s += "font-weight:700;"; }
                if f.italic { s += "font-style:italic;"; }
                if f.underline || f.strike { s += &format!("text-decoration:{}{};", if f.underline { "underline " } else { "" }, if f.strike { "line-through" } else { "" }); }
                if let Some(c) = &f.color { s += &format!("color:#{c};"); }
                if let Some(c) = &f.fill { s += &format!("background:#{c};"); }
                let side = match f.align { Some(Align::Left) => "left", Some(Align::Center) => "center", Some(Align::Right) => "right", None => match c.value { Value::Num(_) => "right", Value::Bool(_) | Value::Err(_) => "center", _ => "left" } };
                s += &format!("text-align:{side};");
                for (i, edge) in ["top", "right", "bottom", "left"].iter().enumerate().filter(|(i, _)| f.borders >> i & 1 == 1) {
                    let l = f.lines.as_ref().map(|l| l[i].clone()).unwrap_or_default();
                    let look = match l.style { LineStyle::Medium => "1.5pt solid", LineStyle::Thick => "2.25pt solid", LineStyle::Dashed => ".5pt dashed", LineStyle::Dotted => ".5pt dotted", LineStyle::Double => "2.25pt double", _ => ".5pt solid" };
                    s += &format!("border-{edge}:{look} #{};", l.color.as_deref().unwrap_or("000000"));
                }
                let t = value::display(&c.value, f).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\n', "<br>");
                o += &format!("<td style=\"{s}\">{t}</td>");
            }
            o.push_str("</tr>");
        }
        o + "</table>"
    }

    /// Excel's "XML Spreadsheet", so Excel gets exact values and formats.
    pub fn to_excel(&self) -> Vec<u8> {
        let mut looks: Vec<&Format> = vec![];
        let mut ids: std::collections::HashMap<&Format, usize> = Default::default();
        let mut table = Xml::new("Table").with("ss:ExpandedColumnCount", &self.rect.cols().to_string()).with("ss:ExpandedRowCount", &self.rows.len().to_string());
        for row in self.cells.chunks(self.rect.cols() as usize) {
            let mut r = Xml::new("Row");
            for (i, c) in row.iter().enumerate() {
                let Some(c) = c else { continue };
                let id = *ids.entry(&c.fmt).or_insert_with(|| { looks.push(&c.fmt); looks.len() });
                let mut e = Xml::new("Cell").with("ss:Index", &(i + 1).to_string()).with("ss:StyleID", &format!("s{id}"));
                let data = match &c.value { Value::Empty => None, Value::Num(n) => Some(("Number", n.to_string())), Value::Text(t) => Some(("String", t.clone())), Value::Bool(b) => Some(("Boolean", u8::from(*b).to_string())), Value::Err(_) => Some(("Error", value::display(&c.value, &c.fmt))) };
                if let Some((kind, t)) = data { e.push(Xml::new("Data").with("ss:Type", kind).text(&t)); }
                r.push(e);
            }
            table.push(r);
        }
        let mut styles = Xml::new("Styles").child(Xml::new("Style").with("ss:ID", "Default").child(Xml::new("Font").with("ss:FontName", "Calibri").with("ss:Size", "11")));
        for (i, f) in looks.iter().enumerate() {
            let hex = |c: &Option<String>| format!("#{}", c.as_deref().unwrap_or("000000"));
            let mut s = Xml::new("Style").with("ss:ID", &format!("s{}", i + 1));
            let mut a = Xml::new("Alignment").with("ss:Vertical", match f.valign { Some(VAlign::Top) => "Top", Some(VAlign::Middle) => "Center", _ => "Bottom" });
            if let Some(h) = f.align { a.set("ss:Horizontal", match h { Align::Left => "Left", Align::Center => "Center", Align::Right => "Right" }); }
            if f.wrap { a.set("ss:WrapText", "1"); }
            if f.indent > 0 { a.set("ss:Indent", &f.indent.to_string()); }
            s.push(a);
            let mut b = Xml::new("Borders");
            for (i, side) in SIDES.iter().enumerate().filter(|(i, _)| f.borders >> i & 1 == 1) {
                let l = f.lines.as_ref().map(|l| l[i].clone()).unwrap_or_default();
                let (_, kind, weight) = STYLES.iter().find(|s| s.0 == l.style).unwrap_or(&STYLES[0]);
                b.push(Xml::new("Border").with("ss:Position", side).with("ss:LineStyle", kind).with("ss:Weight", weight).with("ss:Color", &hex(&l.color)));
            }
            s.push(b);
            let mut t = Xml::new("Font").with("ss:FontName", f.font.as_deref().unwrap_or("Calibri")).with("ss:Size", &(f64::from(f.size.unwrap_or(110)) / 10.0).to_string()).with("ss:Color", &hex(&f.color));
            for (k, on) in [("ss:Bold", f.bold), ("ss:Italic", f.italic), ("ss:StrikeThrough", f.strike)] { if on { t.set(k, "1"); } }
            if f.underline { t.set("ss:Underline", "Single"); }
            s.push(t);
            if f.fill.is_some() { s.push(Xml::new("Interior").with("ss:Color", &hex(&f.fill)).with("ss:Pattern", "Solid")); }
            s.push(Xml::new("NumberFormat").with("ss:Format", &write_code(f)));
            styles.push(s);
        }
        Xml::new("Workbook").with("xmlns", "urn:schemas-microsoft-com:office:spreadsheet").with("xmlns:ss", "urn:schemas-microsoft-com:office:spreadsheet")
            .child(styles).child(Xml::new("Worksheet").with("ss:Name", "Sheet1").child(table)).to_bytes()
    }
    /// How many cells were copied, so that huge copies can stay plain.
    pub fn cells(&self) -> usize { self.cells.len() }
    /// Rows and columns.
    pub fn size(&self) -> (u32, u32) { (self.rows.len() as u32, self.rect.cols()) }
}
