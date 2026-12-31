//! Opening and saving Excel files.
//!
//! The file that was opened is kept in memory. Saving copies it, replays inserted and deleted rows,
//! columns and sheets, and then writes only what differs, so that other parts are carried over.
use crate::formula::{self, col_name, Expr};
use crate::carry::Origin;
use crate::structure::Op;
use crate::tables::{self, Table};
use crate::value::{literal_input, symbol_after, Align, ErrorKind, Format, Line, LineStyle, NumFmt, VAlign, Value};
use std::sync::Arc;
use crate::workbook::{Cell, Rect, Sheet, Workbook, MAX_COLS, MAX_ROWS};
use std::path::Path;
use umya_spreadsheet::structs::{Color, Coordinate, Pane, PaneStateValues, PaneValues, SheetStateValues, SheetView, Worksheet};
use umya_spreadsheet::{ Cell as XCell, CellRawValue, HorizontalAlignmentValues as H, VerticalAlignmentRunValues as Vr, VerticalAlignmentValues as V, Style, drawing::Theme};

pub(crate) fn read_color(c: &Color, theme: &Theme) -> Option<String> {
    let s = c.argb_with_theme(theme);
    let rgb = s.get(s.len().checked_sub(6)?..)?.to_uppercase();
    rgb.bytes().all(|b| b.is_ascii_hexdigit()).then_some(rgb)
}

/// Works out the kind of number from an Excel format code such as `#,##0.00` or `dd/mm/yyyy`.
fn read_code(code: &str) -> (NumFmt, Option<u8>, Option<String>) {
    let code = code.split(';').next().unwrap_or("");
    let (mut plain, mut symbol) = (String::new(), None);
    let known = |s: &str| ["$", "€", "£", "¥", "lei", "MDL", "RON"].into_iter().find(|k| s.contains(k)).map(String::from);
    let mut it = code.chars();
    while let Some(ch) = it.next() {
        match ch {
            '"' => { let s: String = it.by_ref().take_while(|c| *c != '"').collect(); symbol = symbol.or(known(&s)); }
            '[' => {
                // [$€-407] is a symbol with a language; [$-409] is only a language.
                let s: String = it.by_ref().take_while(|c| *c != ']').collect();
                let s = s.strip_prefix('$').and_then(|s| s.split('-').next()).unwrap_or("").trim().to_string();
                if !s.is_empty() && s.chars().count() <= 5 { symbol = symbol.or(Some(s)); }
            }
            '\\' | '_' | '*' => { let c = it.next(); symbol = symbol.or(c.and_then(|c| known(&c.to_string()))); }
            '$' | '€' | '£' | '¥' => symbol = symbol.or(Some(ch.to_string())),
            _ => plain.push(ch.to_ascii_lowercase()),
        }
    }
    if plain.contains("general") || plain.contains('@') || plain.is_empty() { return (NumFmt::General, None, None); }
    if plain.contains(['y', 'd']) { return (NumFmt::Date, None, None); }
    if plain.contains(['h', 's', 'e', '/']) { return (NumFmt::General, None, None); }
    let places = plain.split_once('.').map_or(0, |(_, f)| f.chars().take_while(|c| matches!(c, '0' | '#')).count()) as u8;
    let kind = if plain.contains('%') { NumFmt::Percent } else if symbol.is_some() { NumFmt::Currency }
        else if plain.contains(',') { NumFmt::Number } else { NumFmt::General };
    // Two decimals (none for percent) are what Gridwell uses when nothing is set.
    let usual = match kind { NumFmt::Percent => Some(0), NumFmt::General => None, _ => Some(2) };
    (kind, Some(places).filter(|p| Some(*p) != usual), symbol.filter(|s| kind == NumFmt::Currency && s != "$"))
}

pub(crate) fn write_code(f: &Format) -> String {
    let places = |d: u8| { let n = f.decimals.unwrap_or(d) as usize; if n == 0 { String::new() } else { format!(".{}", "0".repeat(n)) } };
    match f.num {
        NumFmt::General => if f.decimals.is_some() { format!("0{}", places(0)) } else { "General".into() },
        NumFmt::Number => format!("#,##0{}", places(2)),
        NumFmt::Currency => {
            let sym = f.symbol.as_deref().unwrap_or("$");
            if symbol_after(sym) { format!("#,##0{}\\ \"{sym}\"", places(2)) } else { format!("\"{sym}\"#,##0{}", places(2)) }
        }
        NumFmt::Percent => format!("0{}%", places(0)),
        NumFmt::Date => "yyyy\\-mm\\-dd".into(),
        NumFmt::Custom => f.code.clone().unwrap_or_else(|| "General".into()),
    }
}

/// The number part of a format, from Excel's code.
pub(crate) fn code_format(code: &str) -> Format {
    let (num, decimals, symbol) = read_code(code);
    let mut f = Format { num, decimals, symbol, ..Format::default() };
    // Anything the simple kinds would show differently keeps its own code.
    let bare = |c: &str| c.replace(['\\', '"'], "").to_ascii_lowercase();
    let short_date = matches!(bare(code).as_str(), "mm-dd-yy" | "m/d/yyyy" | "m/d/yy");
    if bare(code) != bare(&write_code(&f)) && !code.eq_ignore_ascii_case("general") && !code.is_empty() && !short_date { f = Format { num: NumFmt::Custom, code: Some(code.into()), ..Format::default() }; }
    f
}

fn read_format(s: &Style, theme: &Theme) -> Format {
    let mut f = code_format(s.numbering_format().map_or("General", |n| n.format_code()));
    if let Some(b) = s.borders() {
        for (i, edge) in [b.top(), b.right(), b.bottom(), b.left()].into_iter().enumerate() {
            if edge.border_style() == "none" { continue; }
            f.borders |= 1 << i;
            let line = Line { style: match edge.border_style() { "medium" => LineStyle::Medium, "thick" => LineStyle::Thick, "dashed" | "mediumDashed" | "dashDot" | "mediumDashDot" | "slantDashDot" => LineStyle::Dashed, "dotted" | "dashDotDot" | "mediumDashDotDot" => LineStyle::Dotted, "double" => LineStyle::Double, "hair" => LineStyle::Hair, _ => LineStyle::Thin }, color: edge.color().and_then(|c| read_color(&c, theme)).filter(|c| c != "000000") };
            if line != Line::default() { f.lines.get_or_insert_default()[i] = line; }
        }
    }
    if let Some(font) = s.font() {
        f.bold = font.bold();
        f.italic = font.italic();
        f.strike = font.strikethrough();
        f.font = Some(font.name().to_string()).filter(|n| !n.is_empty() && n != "Calibri" && n != "Aptos Narrow");
        f.size = Some((font.size() * 10.0).round() as u16).filter(|s| *s != 110 && *s != 0);
        // `font.underline()` says "single" even when nothing is set; this accessor does not.
        f.underline = *font.font_underline().val() != umya_spreadsheet::UnderlineValues::None;
        f.double = matches!(font.font_underline().val(), umya_spreadsheet::UnderlineValues::Double | umya_spreadsheet::UnderlineValues::DoubleAccounting);
        f.script = match font.vertical_text_alignment().val() { Vr::Superscript => 1, Vr::Subscript => -1, Vr::Baseline => 0 };
        // Black is the normal text colour, so it counts as no colour.
        f.color = read_color(font.color(), theme).filter(|c| c != "000000");
    }
    if let Some(a) = s.alignment() {
        f.wrap = a.wrap_text();
        f.indent = (a.indent() % 1000).min(15) as u8;
        f.shrink = a.indent() / 1000 & 1 == 1;
        f.rotate = match a.text_rotation() { 255 => 255, d @ 0..=90 => d as i16, d => 90 - d.min(180) as i16 };
        f.valign = match a.vertical() { V::Top => Some(VAlign::Top), V::Center | V::Justify | V::Distributed => Some(VAlign::Middle), V::Bottom => None };
    }
    if let Some(p) = s.protection() { (f.unlocked, f.veiled) = (!p.locked(), p.clone().hidden()); }
    f.align = s.alignment().and_then(|a| match a.horizontal() {
        H::Left => Some(Align::Left),
        H::Center | H::CenterContinuous => Some(Align::Center),
        H::Right => Some(Align::Right),
        _ => None,
    });
    f.fill = s.background_color().and_then(|c| read_color(c, theme));
    f
}

/// Changes only what differs, so borders, fonts and other formats survive.
fn write_format(s: &mut Style, theme: &Theme, new: &Format) {
    let old = read_format(s, theme);
    if old.bold != new.bold { s.font_mut().set_bold(new.bold); }
    if old.italic != new.italic { s.font_mut().set_italic(new.italic); }
    if (old.underline, old.double) != (new.underline, new.double) { s.font_mut().set_underline(if !new.underline { "none" } else if new.double { "double" } else { "single" }); }
    if old.script != new.script { s.font_mut().vertical_text_alignment_mut().set_val(match new.script { 1 => Vr::Superscript, -1 => Vr::Subscript, _ => Vr::Baseline }); }
    if old.rotate != new.rotate { s.alignment_mut().set_text_rotation(if new.rotate < 0 { 90 + new.rotate.unsigned_abs() } else { new.rotate.unsigned_abs() }.into()); }
    if (old.unlocked, old.veiled) != (new.unlocked, new.veiled) { let p = s.protection_mut(); p.set_locked(!new.unlocked); p.set_hidden(new.veiled); }
    if old.strike != new.strike { s.font_mut().set_strikethrough(new.strike); }
    if old.font != new.font { s.font_mut().set_name(new.font.clone().unwrap_or_else(|| "Calibri".into())); }
    if old.size != new.size { s.font_mut().set_size(f64::from(new.size.unwrap_or(110)) / 10.0); }
    if old.wrap != new.wrap { s.alignment_mut().set_wrap_text(new.wrap); }
    if (old.indent, old.shrink) != (new.indent, new.shrink) { let a = s.alignment_mut(); let more = a.indent() / 1000 & !1; a.set_indent(u32::from(new.indent) + 1000 * (more + u32::from(new.shrink))); }
    if old.valign != new.valign { s.alignment_mut().set_vertical(match new.valign { Some(VAlign::Top) => V::Top, Some(VAlign::Middle) => V::Center, _ => V::Bottom }); }
    if old.color != new.color {
        let mut c = Color::default();
        c.set_argb_str(format!("FF{}", new.color.as_deref().unwrap_or("000000")));
        s.font_mut().set_color(c);
    }
    if old.align != new.align {
        s.alignment_mut().set_horizontal(match new.align {
            None => H::General, Some(Align::Left) => H::Left, Some(Align::Center) => H::Center, Some(Align::Right) => H::Right,
        });
    }
    if old.fill != new.fill {
        match &new.fill { Some(c) => { s.set_background_color(format!("FF{c}")); } None => { s.remove_fill(); } }
    }
    let line = |f: &Format, i: usize| (f.borders >> i & 1 == 1).then(|| f.lines.as_ref().map(|l| l[i].clone()).unwrap_or_default());
    if (0..4).any(|i| line(&old, i) != line(new, i)) {
        let b = s.borders_mut();
        for (i, edge) in [0, 1, 2, 3].into_iter().zip(["top", "right", "bottom", "left"]) {
            let is = line(new, i);
            if line(&old, i) == is { continue; }
            let x = match edge { "top" => b.top_mut(), "right" => b.right_mut(), "bottom" => b.bottom_mut(), _ => b.left_mut() };
            let Some(l) = is else { x.set_border_style("none"); continue };
            x.set_border_style(match l.style { LineStyle::Thin => "thin", LineStyle::Medium => "medium", LineStyle::Thick => "thick", LineStyle::Dashed => "dashed", LineStyle::Dotted => "dotted", LineStyle::Double => "double", LineStyle::Hair => "hair" });
            let mut c = Color::default();
            c.set_argb_str(format!("FF{}", l.color.as_deref().unwrap_or("000000")));
            x.set_color(c);
        }
    }
    if (old.num, old.decimals, &old.symbol, &old.code) != (new.num, new.decimals, &new.symbol, &new.code) { s.numbering_format_mut().set_format_code(write_code(new)); }
}

fn read_cell(x: &XCell, theme: &Theme, tables: &[Table], sheet: &str) -> Cell {
    let fmt = read_format(x.style(), theme);
    if x.is_formula() && !x.formula().is_empty() { return Cell::from_input(&format!("={}", tables::expand(&formula::from_file(x.formula()), tables, sheet, x.coordinate().row_num() - 1, x.coordinate().col_num() - 1)), fmt); }
    let value = match x.raw_value() {
        CellRawValue::Empty => Value::Empty,
        CellRawValue::Numeric(n) => Value::Num(*n),
        CellRawValue::Bool(b) => Value::Bool(*b),
        CellRawValue::Error(e) => {
            let s = e.to_string();
            ErrorKind::ALL.into_iter().find(|k| k.as_str() == s).map_or(Value::Text(s), Value::Err)
        }
        _ => Value::Text(x.value().into_owned()),
    };
    // Built directly, so the file's own type and format are never guessed again.
    Cell { input: literal_input(&value, &fmt), value, fmt, ..Cell::default() }
}

fn write_result(x: &mut XCell, v: &Value) {
    match v {
        Value::Empty => { x.set_formula_result_blank(); }
        Value::Num(n) => { x.set_formula_result_number(*n); }
        Value::Bool(b) => { x.set_formula_result_bool(*b); }
        Value::Text(s) => { x.set_formula_result_string(s.clone()); }
        // Excel has no #CIRC!, and recalculates the cell itself when it opens the file.
        Value::Err(ErrorKind::Circular) => { x.set_formula_result_number(0.0); }
        Value::Err(e) => { x.cell_value_mut().set_formula_result_error(error_type(*e)); }
    }
}

fn error_type(e: ErrorKind) -> umya_spreadsheet::CellErrorType {
    e.as_str().parse().unwrap_or(umya_spreadsheet::CellErrorType::Value)
}

// Excel stores widths, with their padding, in characters of its default font: about 7 pixels each.
pub(crate) fn to_px(chars: f64) -> f64 { (chars * 7.0).round().clamp(4.0, 1800.0) }
pub(crate) fn to_chars(px: f64) -> f64 { px / 7.0 }

/// Reads "A1:B9" or "'My sheet'!$A$1" as cells.
pub(crate) fn read_range(s: &str) -> Option<(Option<String>, Rect)> {
    match formula::parse(s).ok()? {
        Expr::Area(a) => Some((a.sheet, Rect { r0: a.r0, c0: a.c0, r1: a.r1, c1: a.c1 })),
        _ => None,
    }
}
pub(crate) fn write_range(a: Rect, abs: &str) -> String {
    format!("{abs}{}{abs}{}:{abs}{}{abs}{}", col_name(a.c0), a.r0 + 1, col_name(a.c1), a.r1 + 1)
}

fn read_freeze(ws: &Worksheet) -> (u32, u32) {
    let pane = ws.sheets_views().sheet_view_list().first().and_then(|v| v.pane());
    pane.filter(|p| !matches!(p.state(), PaneStateValues::Split))
        .map_or((0, 0), |p| ((p.vertical_split() as u32).min(20), (p.horizontal_split() as u32).min(10)))
}
fn write_freeze(ws: &mut Worksheet, (rows, cols): (u32, u32)) {
    let views = ws.sheet_views_mut().sheet_view_list_mut();
    if views.is_empty() { views.push(SheetView::default()); }
    let mut pane = Pane::default();
    if (rows, cols) != (0, 0) {
        let mut corner = Coordinate::default();
        corner.set_coordinate(format!("{}{}", col_name(cols), rows + 1));
        pane.set_vertical_split(rows.into()).set_horizontal_split(cols.into()).set_top_left_cell(corner).set_state(PaneStateValues::Frozen)
            .set_active_pane(match (rows, cols) { (_, 0) => PaneValues::BottomLeft, (0, _) => PaneValues::TopRight, _ => PaneValues::BottomRight });
    } else {
        // The library cannot remove a pane, so it becomes one that splits nothing.
        pane.set_state(PaneStateValues::Split);
    }
    views[0].set_pane(pane);
}

fn read_sheet(ws: &Worksheet, theme: &Theme, tables: &[Table]) -> Sheet {
    let mut sheet = Sheet::new(ws.name());
    for x in ws.cells() {
        let (c, r) = (x.coordinate().col_num(), x.coordinate().row_num());
        if c == 0 || r == 0 || c > MAX_COLS || r > MAX_ROWS { continue; }
        let cell = read_cell(x, theme, tables, ws.name());
        if cell != Cell::default() { sheet.cells.insert((c - 1, r - 1), cell); }
    }
    read_looks(ws, theme, &mut sheet);
    sheet
}
fn read_looks(ws: &Worksheet, theme: &Theme, sheet: &mut Sheet) {
    sheet.hidden = ws.row_dimensions().iter().filter(|r| r.hidden() && (1..=MAX_ROWS).contains(&r.row_num())).map(|r| r.row_num() - 1).collect();
    sheet.heights = ws.row_dimensions().iter().filter(|r| r.custom_height() && r.height() > 0.0 && (1..=MAX_ROWS).contains(&r.row_num())).map(|r| (r.row_num() - 1, (r.height() / 0.75).round())).collect();
    sheet.freeze = read_freeze(ws);
    sheet.tab = ws.tab_color().and_then(|c| read_color(c, theme));
    sheet.concealed = !matches!(ws.state(), SheetStateValues::Visible);
    sheet.no_grid = ws.sheets_views().sheet_view_list().first().is_some_and(|v| !v.show_grid_lines());
    sheet.filter = ws.auto_filter().and_then(|f| read_range(&f.range().range())).map(|(_, rect)| crate::structure::Filter { rect, excluded: Default::default() });
    sheet.lists = tables::read(ws);
    if sheet.filter.is_none() { sheet.filter = sheet.lists.iter().find(|l| l.buttons).map(|l| crate::structure::Filter { rect: l.body(), excluded: Default::default() }); }
}
/// The same without the cells.
fn read_sheet_looks(ws: &Worksheet, theme: &Theme) -> Sheet { let mut sheet = Sheet::new(ws.name()); read_looks(ws, theme, &mut sheet); sheet }

/// The library drops these. They travel inside the indent: 1000 for shrink to fit, then one for lines spread out, then the reading order.
fn kept_looks(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut p = ooxml::Package::from_bytes(bytes.to_vec()).ok()?;
    let part = crate::carry::part_of(&p, "/styles")?;
    let text = std::str::from_utf8(p.parts.get(&part)?).ok()?;
    if !["shrinkToFit", "justifyLastLine", "readingOrder"].iter().any(|k| text.contains(k)) { return None; }
    let mut x = p.xml(&part)?.ok()?;
    for xf in ["cellXfs", "cellStyleXfs"].into_iter().flat_map(|k| x.get(k).is_some().then_some(k)).collect::<Vec<_>>() {
        for a in x.get_mut(xf)?.elements_mut().filter_map(|e| e.get_mut("alignment")) {
            let on = |k: &str| u32::from(a.attr(k).is_some_and(|v| v == "1" || v == "true"));
            let more = on("shrinkToFit") + 2 * on("justifyLastLine") + 4 * a.attr("readingOrder").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0).min(2);
            let indent = a.attr("indent").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0).min(250);
            for k in ["shrinkToFit", "justifyLastLine", "readingOrder"] { a.unset(k); }
            if more > 0 { a.set("indent", &(indent + 1000 * more).to_string()); }
        }
    }
    p.set_xml(&part, &x);
    p.to_bytes().ok()
}
/// Puts them back into the styles that the library has written.
pub(crate) fn put_looks(x: &mut ooxml::Xml) {
    for k in ["cellXfs", "cellStyleXfs"] {
        let Some(l) = x.get_mut(k) else { continue };
        for a in l.elements_mut().filter_map(|e| e.get_mut("alignment")) {
            let Some(v) = a.attr("indent").and_then(|v| v.parse::<u32>().ok()).filter(|v| *v >= 1000) else { continue };
            if v % 1000 == 0 { a.unset("indent"); } else { a.set("indent", &(v % 1000).to_string()); }
            let more = v / 1000;
            if more & 1 == 1 { a.set("shrinkToFit", "1"); }
            if more & 2 == 2 { a.set("justifyLastLine", "1"); }
            if more >> 2 > 0 { a.set("readingOrder", &(more >> 2).to_string()); }
        }
    }
}

/// Moves the cells of some columns or rows only.
fn slide(ws: &mut Worksheet, sh: &crate::formula::Shift) {
    let moving: Vec<umya_spreadsheet::Cell> = ws.cells().into_iter().filter(|x| {
        let (c, r) = (x.coordinate().col_num().max(1) - 1, x.coordinate().row_num().max(1) - 1);
        let (x, y) = if sh.rows { (c, r) } else { (r, c) };
        sh.covers(x, x) && y >= sh.at
    }).cloned().collect();
    for x in &moving { ws.remove_cell((x.coordinate().col_num(), x.coordinate().row_num())); }
    for mut x in moving {
        let (c, r) = (x.coordinate().col_num() - 1, x.coordinate().row_num() - 1);
        let Some((r, c)) = sh.cell(r, c) else { continue };
        x.coordinate_mut().set_col_num(c + 1).set_row_num(r + 1);
        ws.set_cell(x);
    }
}

impl Workbook {
    pub fn open(path: &Path) -> Result<Workbook, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Could not open the file: {e}"))?;
        Workbook::open_bytes(&bytes)
    }
    pub fn open_bytes(bytes: &[u8]) -> Result<Workbook, String> {
        let kept = kept_looks(bytes);
        let read = kept.as_deref().unwrap_or(bytes);
        // The library can panic on damaged files; that must not take the app down.
        let book = std::panic::catch_unwind(|| umya_spreadsheet::reader::xlsx::read_reader(std::io::Cursor::new(read), true))
            .map_err(|_| "This file is damaged or is not a supported Excel file.".to_string())?
            .map_err(|e| format!("Could not open the file: {e}"))?;
        let mut book = book;
        let theme = book.theme().clone();
        let tables = tables::all(&book);
        let sheets: Vec<Sheet> = book.sheet_collection().iter().map(|ws| read_sheet(ws, &theme, &tables)).collect();
        if sheets.is_empty() { return Err("This file has no sheets.".into()); }
        let mut wb = Workbook::unready(sheets);
        let package = ooxml::Package::from_bytes(bytes.to_vec()).ok();
        let found = package.as_ref().map(|p| crate::parts::read(p, &mut wb, &theme));
        wb.recalc();
        let Some(found) = found else { return Err("This file is damaged or is not a supported Excel file.".into()) };
        // The file also stores what a list filled, as if typed. Those cells make room for the list again,
        // but only where the formula can be worked out here.
        let mut again = false;
        for (s, a) in found.arrays {
            if *wb.value((s, a.r0, a.c0)) != Value::Err(ErrorKind::Spill) { continue; }
            again = true;
            for (_, r, c) in a.keys(s).skip(1) { if let Some(x) = wb.sheet_mut(s).cells.get_mut(&(c, r)).filter(|x| x.formula.is_none()) { x.input.clear(); x.value = Value::Empty; } }
        }
        if again { wb.recalc(); }
        for (s, f) in found.filters.into_iter().enumerate() { if !f.is_empty() { wb.restore_filter(s, f); } }
        if let Some(p) = package {
            let mut o = Origin::new(p);
            wb.theme = Arc::new(crate::chartlook::theme(Some(&o.pkg)));
            crate::pivotfile::read(&o, &mut wb);
            crate::drawing::read(&mut o, &mut wb);
            wb.origin = Some(Arc::new(o));
        }
        // These are kept as they are in the file, so the library need not carry them along.
        for ws in book.sheet_collection_mut() {
            ws.set_worksheet_drawing(Default::default());
            ws.comments_mut().clear();
            ws.threaded_comments_mut().clear();
            ws.pivot_tables_mut().clear();
            ws.set_ole_objects(Default::default());
            ws.set_conditional_formatting_collection(vec![]);
            ws.merge_cells_mut().clear(); ws.defined_names_mut().clear();
            ws.remove_data_validations(); ws.remove_data_validations_2010(); ws.remove_auto_filter();
        }
        book.defined_names_mut().clear();
        wb.base = Some(book);
        Ok(wb)
    }

    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        // A workbook that did not come from a file has nothing to replay: its sheets are made as they are now.
        let mut book = self.start()?;
        // The library can panic. The user must hear that the file was not saved.
        let bytes = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.pack(&mut book)))
            .map_err(|_| "Could not save the file because something in it is not supported. Save as CSV to keep the values.".to_string())??;
        ooxml::write_file(path, &bytes)?;
        self.mark_saved();
        Ok(())
    }
    fn start(&self) -> Result<umya_spreadsheet::Workbook, String> {
        if let Some(b) = &self.base { return Ok(b.clone()); }
        let mut b = umya_spreadsheet::new_file_empty_worksheet();
        for s in &self.sheets { b.new_sheet(s.name.clone()).map_err(|e| format!("Could not save the sheet: {e}"))?; }
        Ok(b)
    }
    /// The file as it would be saved, for the copy kept in case of a crash.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut book = self.start()?;
        self.pack(&mut book)
    }
    fn pack(&self, book: &mut umya_spreadsheet::Workbook) -> Result<Vec<u8>, String> {
        self.write_into(book)?;
        let mut out = std::io::Cursor::new(Vec::new());
        umya_spreadsheet::writer::xlsx::write_writer(book, &mut out).map_err(|e| format!("Could not save the file: {e}"))?;
        crate::parts::write(&ooxml::Package::from_bytes(out.into_inner())?, self)?.to_bytes()
    }

    fn write_into(&self, book: &mut umya_spreadsheet::Workbook) -> Result<(), String> {
        let theme = book.theme().clone();
        let fail = |e: umya_spreadsheet::XlsxError| format!("Could not save the file: {e}");
        // The library cannot follow every formula whose cells are deleted. Each cell gets its own below.
        let bare = self.base.is_some() && self.ops.iter().any(|o| matches!(o, Op::Shift(_, sh) if sh.delete));
        if bare { for ws in book.sheet_collection_mut() { for x in ws.cells_mut() { if x.is_formula() { x.cell_value_mut().remove_formula(); } } } }
        for op in self.ops.iter().filter(|_| self.base.is_some()) {
            match op {
                Op::Shift(s, sh) => {
                    let ws = book.sheet_mut(*s).map_err(fail)?;
                    if !sh.whole() { slide(ws, sh); continue; }
                    match (sh.rows, sh.delete) {
                        (true, false) => ws.insert_new_row(sh.at + 1, sh.n),
                        (true, true) => ws.remove_row(sh.at + 1, sh.n),
                        (false, false) => ws.insert_new_column_by_index(sh.at + 1, sh.n),
                        (false, true) => ws.remove_column_by_index(sh.at + 1, sh.n),
                    }
                }
                Op::AddSheet(name) => { book.new_sheet(name.clone()).map_err(|e| format!("Could not save the sheet: {e}"))?; }
                Op::Rename(s, name) => book.set_sheet_name(*s, name.clone()).map_err(fail)?,
                Op::DropSheet(s) => { book.remove_sheet(*s).map_err(fail)?; book.set_active_sheet(0); }
                Op::Move(from, to) => { let l = book.sheet_collection_mut(); if from < to { l[*from..=*to].rotate_left(1); } else { l[*to..=*from].rotate_right(1); } }
            }
        }
        for (s, sheet) in self.sheets.iter().enumerate() { tables::agree(book.sheet_mut(s).map_err(fail)?, sheet); }
        let tables = tables::all(book);
        for (s, sheet) in self.sheets.iter().enumerate() {
            let ws = book.sheet_mut(s).map_err(fail)?;
            let (blank, name) = (Cell::default(), ws.name().to_string());

            // Cells the file has and Gridwell no longer does.
            let gone: Vec<(u32, u32)> = ws.cells().iter().map(|x| (x.coordinate().col_num(), x.coordinate().row_num()))
                .filter(|(c, r)| *c > 0 && *r > 0 && !sheet.cells.contains_key(&(c - 1, r - 1))).collect();
            let ours = sheet.cells.iter().map(|(&(c, r), x)| ((c + 1, r + 1), x)).chain(gone.into_iter().map(|k| (k, &blank)));
            for (at, cell) in ours {
                if cell.fmt == Format::default() && cell.value == Value::Empty && cell.input.is_empty() && ws.cell(at).is_none() { continue; }
                let x = ws.cell_mut(at);
                let was = read_cell(x, &theme, &tables, &name);
                if was.fmt != cell.fmt { write_format(x.style_mut(), &theme, &cell.fmt); }
                let changed = was.input != cell.input || was.formula.is_some() != cell.formula.is_some();
                if cell.formula.is_some() {
                    // A shared formula is stored once for many cells; each gets its own, so that
                    // changing the first cell cannot break the rest.
                    if changed || x.formula_shared_index().is_some() { x.set_formula(formula::to_file(&cell.input[1..])); }
                    // #NAME? means Gridwell lacks the function: keep the result Excel stored, if any.
                    if changed && !bare || cell.value != Value::Err(ErrorKind::Name) { write_result(x, &cell.value); }
                } else if changed || was.value != cell.value {
                    match &cell.value {
                        Value::Empty => { x.set_blank(); }
                        Value::Num(n) => { x.set_value_number(*n); }
                        Value::Bool(b) => { x.set_value_bool(*b); }
                        Value::Text(t) => { x.set_value_string(t.clone()); }
                        Value::Err(e) => { x.set_error(e.as_str()); }
                    }
                }
            }
            let hidden: Vec<u32> = ws.row_dimensions().iter().filter(|r| r.hidden()).map(|r| r.row_num()).collect();
            for r in hidden { if r > 0 && !sheet.hidden.contains(&(r - 1)) { ws.row_dimension_mut(r).set_hidden(false); } }
            for &r in &sheet.hidden { ws.row_dimension_mut(r + 1).set_hidden(true); }
            for &r in sheet.rows.levels.keys().chain(&sheet.rows.folded) { ws.row_dimension_mut(r + 1); }
            let was = read_sheet_looks(ws, &theme);
            for (&r, &h) in &sheet.heights { if was.heights.get(&r) != Some(&h) { ws.row_dimension_mut(r + 1).set_height(h * 0.75).set_custom_height(true); } }
            for r in was.heights.keys() { if !sheet.heights.contains_key(r) { ws.row_dimension_mut(r + 1).set_height(sheet.row * 0.75).set_custom_height(false); } }
            if was.tab != sheet.tab { match &sheet.tab { Some(c) => { let mut x = Color::default(); x.set_argb_str(format!("FF{c}")); ws.set_tab_color(x); } None => { ws.remove_tab_color(); } } }
            if was.concealed != sheet.concealed { ws.set_state(if sheet.concealed { SheetStateValues::Hidden } else { SheetStateValues::Visible }); }
            if was.no_grid != sheet.no_grid {
                let views = ws.sheet_views_mut().sheet_view_list_mut();
                if views.is_empty() { views.push(SheetView::default()); }
                views[0].set_show_grid_lines(!sheet.no_grid);
            }
            if read_freeze(ws) != sheet.freeze { write_freeze(ws, sheet.freeze); }
            let was = ws.auto_filter().and_then(|f| read_range(&f.range().range())).map(|x| x.1);
            match sheet.filter.as_ref().filter(|f| !sheet.lists.iter().any(|l| l.filtered(f.rect))) {
                None => if ws.auto_filter().is_some() { ws.remove_auto_filter() },
                // Conditions stored in the file no longer apply once the user has chosen others.
                Some(f) => if was != Some(f.rect) || !f.excluded.is_empty() { ws.set_auto_filter(write_range(f.rect, "")) },
            }
        }
        Ok(())
    }
}
