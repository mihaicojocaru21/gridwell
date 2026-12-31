//! Formula text -> syntax tree, plus moving references when a formula is copied.
use crate::value::ErrorKind;
use crate::workbook::{MAX_COLS, MAX_ROWS};
use std::ops::Range;

const MAX_LEN: usize = 8192;
/// Limits on tree depth, so that no formula can exhaust the stack.
const MAX_NESTING: usize = 64;
const MAX_OPERATORS: usize = 512;

#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub sheet: Option<String>,
    pub r0: u32, pub c0: u32, pub r1: u32, pub c1: u32,
}
impl Area {
    pub(crate) fn rect(&self) -> crate::workbook::Rect { crate::workbook::Rect { r0: self.r0, c0: self.c0, r1: self.r1, c1: self.c1 } }
    pub fn is_single(&self) -> bool { self.r0 == self.r1 && self.c0 == self.c1 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op { Add, Sub, Mul, Div, Pow, Concat, Eq, Ne, Lt, Le, Gt, Ge }

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Text(String),
    Bool(bool),
    Err(ErrorKind),
    /// An argument left blank, as in IF(A1,,2).
    Missing,
    Area(Area),
    Neg(Box<Expr>),
    Percent(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Func(String, Vec<Expr>),
    /// What a part gives, called as a function: LAMBDA(x,x+1)(2).
    Call(Box<Expr>, Vec<Expr>),
    /// A name the user gave to cells or a value, or one made by LET.
    Name(String),
    /// All the cells filled by the formula in this one, as in A1#.
    Spill(Area),
    /// {1,2;3,4}: the number of columns, and the items row by row.
    Array(usize, Vec<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Axis { at: u32, abs: bool }

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64), Text(String), Err(ErrorKind),
    Ident(String), Sheet(String),
    Cell { row: Axis, col: Axis },
    Cols(Axis, Axis), Rows(Axis, Axis),
    Op(Op), Percent, Open, Close, Sep, RowSep, Colon, Hash, BraceOpen, BraceClose,
}

pub fn col_name(mut c: u32) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (c % 26) as u8);
        if c < 26 { break; }
        c = c / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}

/// Reads `$A` or `$12` at `i`; returns the axis and where it ends.
fn axis(b: &[u8], mut i: usize, letters: bool) -> Option<(Axis, usize)> {
    let abs = b.get(i) == Some(&b'$');
    if abs { i += 1; }
    let start = i;
    let mut n: u32 = 0;
    while let Some(&ch) = b.get(i) {
        let (digit, base) = if letters && ch.is_ascii_alphabetic() { ((ch.to_ascii_uppercase() - b'A') as u32 + 1, 26) }
            else if !letters && ch.is_ascii_digit() { ((ch - b'0') as u32, 10) } else { break };
        if i - start >= 7 { return None; }
        n = n.checked_mul(base)?.checked_add(digit)?;
        i += 1;
    }
    let max = if letters { MAX_COLS } else { MAX_ROWS };
    (i > start && n >= 1 && n <= max).then(|| (Axis { at: n - 1, abs }, i))
}

fn is_word(c: Option<&u8>) -> bool { c.is_some_and(|c| c.is_ascii_alphanumeric() || *c >= 128 || b"_.".contains(c)) }

fn reference(b: &[u8], i: usize) -> Option<(Tok, usize)> {
    let ends = |j: usize| !is_word(b.get(j)) && !matches!(b.get(j), Some(b'(' | b'!' | b'$'));
    if let Some((col, j)) = axis(b, i, true) {
        if let Some((row, k)) = axis(b, j, false) { if ends(k) { return Some((Tok::Cell { row, col }, k)); } }
        if b.get(j) == Some(&b':') {
            if let Some((c2, k)) = axis(b, j + 1, true) { if ends(k) { return Some((Tok::Cols(col, c2), k)); } }
        }
    }
    let (r1, j) = axis(b, i, false)?;
    if b.get(j) != Some(&b':') { return None; }
    let (r2, k) = axis(b, j + 1, false)?;
    ends(k).then_some((Tok::Rows(r1, r2), k))
}

fn quoted(s: &str, i: usize, q: char) -> Result<(String, usize), String> {
    let mut out = String::new();
    let mut it = s[i + 1..].char_indices().peekable();
    while let Some((k, ch)) = it.next() {
        if ch != q { out.push(ch); continue; }
        if it.peek().is_some_and(|p| p.1 == q) { it.next(); out.push(q); } else { return Ok((out, i + 1 + k + 1)); }
    }
    Err("A quotation mark is missing.".into())
}

/// `s` is the formula without its leading "=".
fn lex(s: &str) -> Result<Vec<(Tok, Range<usize>)>, String> {
    if s.len() > MAX_LEN { return Err("This formula is too long.".into()); }
    let b = s.as_bytes();
    let mut out: Vec<(Tok, Range<usize>)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let two = b.get(i + 1).copied();
        let tok = match b[i] {
            c if c.is_ascii_whitespace() => { i += 1; continue; }
            b'"' => { let (t, e) = quoted(s, i, '"')?; i = e; Tok::Text(t) }
            b'\'' => {
                let (t, e) = quoted(s, i, '\'')?;
                if b.get(e) != Some(&b'!') { return Err("A sheet name must be followed by \"!\".".into()); }
                i = e + 1;
                Tok::Sheet(t)
            }
            b'#' if matches!(out.last(), Some((Tok::Cell { .. }, r)) if r.end == i) => { i += 1; Tok::Hash }
            b'#' => {
                let e = ErrorKind::ALL.into_iter().find(|e| s[i..].starts_with(e.as_str())).ok_or("Unexpected \"#\".")?;
                i += e.as_str().len();
                Tok::Err(e)
            }
            b'<' if two == Some(b'>') => { i += 2; Tok::Op(Op::Ne) }
            b'<' if two == Some(b'=') => { i += 2; Tok::Op(Op::Le) }
            b'>' if two == Some(b'=') => { i += 2; Tok::Op(Op::Ge) }
            c @ (b'<' | b'>' | b'=' | b'+' | b'-' | b'*' | b'/' | b'^' | b'&' | b'%' | b'(' | b')' | b',' | b';' | b':' | b'{' | b'}') => {
                i += 1;
                match c {
                    b'<' => Tok::Op(Op::Lt), b'>' => Tok::Op(Op::Gt), b'=' => Tok::Op(Op::Eq),
                    b'+' => Tok::Op(Op::Add), b'-' => Tok::Op(Op::Sub), b'*' => Tok::Op(Op::Mul),
                    b'/' => Tok::Op(Op::Div), b'^' => Tok::Op(Op::Pow), b'&' => Tok::Op(Op::Concat),
                    b'%' => Tok::Percent, b'(' => Tok::Open, b')' => Tok::Close, b':' => Tok::Colon,
                    b';' => Tok::RowSep, b'{' => Tok::BraceOpen, b'}' => Tok::BraceClose,
                    _ => Tok::Sep,
                }
            }
            _ => {
                if let Some((t, e)) = reference(b, i) { i = e; t }
                else if b[i].is_ascii_digit() || b[i] == b'.' {
                    while b.get(i).is_some_and(|c| c.is_ascii_digit() || *c == b'.') { i += 1; }
                    if matches!(b.get(i), Some(b'e' | b'E')) {
                        let mut j = i + 1;
                        if matches!(b.get(j), Some(b'+' | b'-')) { j += 1; }
                        if b.get(j).is_some_and(u8::is_ascii_digit) {
                            while b.get(j).is_some_and(u8::is_ascii_digit) { j += 1; }
                            i = j;
                        }
                    }
                    let n: f64 = s[start..i].parse().map_err(|_| format!("\"{}\" is not a number.", &s[start..i]))?;
                    if !n.is_finite() { return Err("That number is too large.".into()); }
                    Tok::Num(n)
                } else if is_word(Some(&b[i])) {
                    while is_word(b.get(i)) { i += 1; }
                    let word = s[start..i].to_string();
                    if b.get(i) == Some(&b'!') { i += 1; Tok::Sheet(word) } else { Tok::Ident(word) }
                } else {
                    return Err(format!("Unexpected \"{}\".", s[i..].chars().next().unwrap()));
                }
            }
        };
        out.push((tok, start..i));
    }
    Ok(out)
}

struct Parser { toks: Vec<Tok>, pos: usize, depth: usize, ops: usize }

pub fn parse(s: &str) -> Result<Expr, String> {
    let toks = lex(s)?.into_iter().map(|t| t.0).collect();
    let mut p = Parser { toks, pos: 0, depth: 0, ops: 0 };
    let e = p.expr(0)?;
    match p.peek() {
        None => Ok(e),
        Some(Tok::Close) => Err("There is an extra \")\".".into()),
        Some(_) => Err("An operator such as + or * is missing.".into()),
    }
}

fn binding(op: Op) -> u8 {
    match op {
        Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => 1,
        Op::Concat => 2,
        Op::Add | Op::Sub => 3,
        Op::Mul | Op::Div => 4,
        Op::Pow => 5,
    }
}

impl Parser {
    fn peek(&self) -> Option<&Tok> { self.toks.get(self.pos) }
    fn eat(&mut self, t: &Tok) -> bool {
        let hit = self.peek() == Some(t);
        if hit { self.pos += 1; }
        hit
    }
    fn count_op(&mut self) -> Result<(), String> {
        self.ops += 1;
        if self.ops > MAX_OPERATORS { Err("This formula has too many operators.".into()) } else { Ok(()) }
    }

    fn expr(&mut self, min: u8) -> Result<Expr, String> {
        self.depth += 1;
        if self.depth > MAX_NESTING { return Err("This formula is nested too deeply.".into()); }
        let mut left = self.unary()?;
        while let Some(&Tok::Op(op)) = self.peek() {
            let bp = binding(op);
            if bp <= min { break; }
            self.pos += 1;
            self.count_op()?;
            // Every operator groups to the left, including ^, as in Excel.
            left = Expr::Bin(op, Box::new(left), Box::new(self.expr(bp)?));
        }
        self.depth -= 1;
        Ok(left)
    }

    // A minus sign binds tighter than ^, so -2^2 is 4, as in Excel.
    fn unary(&mut self) -> Result<Expr, String> {
        let mut negs = 0;
        loop {
            if self.eat(&Tok::Op(Op::Sub)) { negs += 1; self.count_op()?; }
            else if !self.eat(&Tok::Op(Op::Add)) { break; }
        }
        let mut e = self.primary()?;
        while matches!(e, Expr::Func(..) | Expr::Call(..)) && self.eat(&Tok::Open) { self.count_op()?; let Expr::Func(_, args) = self.call("LAMBDA")? else { unreachable!() }; e = Expr::Call(Box::new(e), args); }
        while self.eat(&Tok::Percent) { self.count_op()?; e = Expr::Percent(Box::new(e)); }
        for _ in 0..negs { e = Expr::Neg(Box::new(e)); }
        Ok(e)
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let tok = self.peek().cloned().ok_or("The formula is incomplete.")?;
        self.pos += 1;
        match tok {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Text(t) => Ok(Expr::Text(t)),
            Tok::Err(e) => {
                // A range that lost one end, such as #REF!:B2.
                if self.eat(&Tok::Colon) { self.pos += 1; }
                Ok(Expr::Err(e))
            }
            Tok::Open => {
                let e = self.expr(0)?;
                if self.eat(&Tok::Close) { Ok(e) } else { Err("A closing \")\" is missing.".into()) }
            }
            Tok::Sheet(name) => {
                self.pos += 1;
                match self.toks.get(self.pos - 1).cloned() {
                    Some(Tok::Err(e)) => Ok(Expr::Err(e)),
                    Some(t) => self.area(t, Some(name)),
                    None => Err("A cell is missing after the sheet name.".into()),
                }
            }
            Tok::Ident(name) => {
                if self.eat(&Tok::Open) { return self.call(&name); }
                match name.to_ascii_uppercase().as_str() {
                    "TRUE" => Ok(Expr::Bool(true)),
                    "FALSE" => Ok(Expr::Bool(false)),
                    _ => Ok(Expr::Name(name)),
                }
            }
            Tok::BraceOpen => self.array(),
            t @ (Tok::Cell { .. } | Tok::Cols(..) | Tok::Rows(..)) => self.area(t, None),
            _ => Err("A value is missing in the formula.".into()),
        }
    }

    fn array(&mut self) -> Result<Expr, String> {
        let (mut items, mut width, mut row) = (vec![], None, 0);
        loop {
            items.push(match self.unary()? {
                Expr::Neg(x) if matches!(*x, Expr::Num(_)) => { let Expr::Num(n) = *x else { unreachable!() }; Expr::Num(-n) }
                x @ (Expr::Num(_) | Expr::Text(_) | Expr::Bool(_) | Expr::Err(_)) => x,
                _ => return Err("Braces can only hold numbers, texts, TRUE and FALSE.".into()),
            });
            row += 1;
            if self.eat(&Tok::Sep) { continue; }
            if *width.get_or_insert(row) != row { return Err("Every row between the braces needs the same number of items.".into()); }
            row = 0;
            if self.eat(&Tok::RowSep) { continue; }
            return if self.eat(&Tok::BraceClose) { Ok(Expr::Array(width.unwrap(), items)) } else { Err("A closing \"}\" is missing.".into()) };
        }
    }

    fn area(&mut self, t: Tok, sheet: Option<String>) -> Result<Expr, String> {
        let (r0, c0, r1, c1) = match t {
            Tok::Cell { row, col } => {
                if self.eat(&Tok::Colon) {
                    if let Some(&Tok::Err(e)) = self.peek() { self.pos += 1; return Ok(Expr::Err(e)); }
                    let Some(Tok::Cell { row: r2, col: c2 }) = self.peek().cloned() else {
                        return Err("The range is incomplete.".into());
                    };
                    self.pos += 1;
                    (row.at, col.at, r2.at, c2.at)
                } else if self.eat(&Tok::Hash) {
                    return Ok(Expr::Spill(Area { sheet, r0: row.at, c0: col.at, r1: row.at, c1: col.at }));
                } else { (row.at, col.at, row.at, col.at) }
            }
            Tok::Cols(a, b) => (0, a.at, MAX_ROWS - 1, b.at),
            Tok::Rows(a, b) => (a.at, 0, b.at, MAX_COLS - 1),
            _ => return Err("A cell is missing after the sheet name.".into()),
        };
        Ok(Expr::Area(Area { sheet, r0: r0.min(r1), c0: c0.min(c1), r1: r0.max(r1), c1: c0.max(c1) }))
    }

    fn call(&mut self, name: &str) -> Result<Expr, String> {
        let name = name.to_ascii_uppercase();
        let name = name.trim_start_matches("_XLFN.").trim_start_matches("_XLWS.").to_string();
        let mut args = Vec::new();
        if self.eat(&Tok::Close) { return Ok(Expr::Func(name, args)); }
        loop {
            args.push(if matches!(self.peek(), Some(Tok::Sep | Tok::RowSep | Tok::Close)) { Expr::Missing } else { self.expr(0)? });
            if self.eat(&Tok::Close) { return Ok(Expr::Func(name, args)); }
            if !self.eat(&Tok::Sep) && !self.eat(&Tok::RowSep) { return Err(format!("A closing \")\" is missing after {name}.")); }
        }
    }
}

fn show(a: Axis, letters: bool) -> String {
    format!("{}{}", if a.abs { "$" } else { "" }, if letters { col_name(a.at) } else { (a.at + 1).to_string() })
}

/// Inserting or deleting `n` rows (or columns) at `at`. With a `band` only the cells in those columns (or rows) move.
#[derive(Clone, Copy, Debug)]
pub struct Shift { pub rows: bool, pub at: u32, pub n: u32, pub delete: bool, pub band: (u32, u32) }
pub const ALL: (u32, u32) = (0, u32::MAX);
impl Shift {
    pub fn whole(&self) -> bool { self.band == ALL }
    /// Whether something from row (or column) `a` to `b`, counted across the way things move, is moved as one piece.
    pub fn covers(&self, a: u32, b: u32) -> bool { self.band.0 <= a.min(b) && a.max(b) <= self.band.1 }
    pub fn cell(&self, r: u32, c: u32) -> Option<(u32, u32)> {
        let (x, y) = if self.rows { (c, r) } else { (r, c) };
        if !self.covers(x, x) { return Some((r, c)); }
        self.one(y).map(|y| if self.rows { (y, c) } else { (r, y) })
    }
    fn max(&self) -> u32 { if self.rows { MAX_ROWS } else { MAX_COLS } }
    /// Where a single row or column ends up; None if it is deleted.
    pub fn one(&self, x: u32) -> Option<u32> {
        if x < self.at { return Some(x); }
        if self.delete { return (x >= self.at + self.n).then(|| x - self.n); }
        Some(x + self.n).filter(|x| *x < self.max())
    }
    /// Where a range ends up. It shrinks when part of it is deleted and grows when rows go inside it.
    pub fn span(&self, lo: u32, hi: u32) -> Option<(u32, u32)> {
        if !self.delete {
            let hi = if hi >= self.at { (hi + self.n).min(self.max() - 1) } else { hi };
            return self.one(lo).map(|lo| (lo, hi));
        }
        let end = self.at + self.n;
        let lo = if lo >= end { lo - self.n } else { lo.min(self.at) };
        let hi = if hi >= end { hi - self.n } else if hi >= self.at { self.at.checked_sub(1)? } else { hi };
        (lo <= hi).then_some((lo, hi))
    }
}

pub fn quote_sheet(name: &str) -> String {
    let plain = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && reference(name.as_bytes(), 0).is_none();
    if plain { name.into() } else { format!("'{}'", name.replace('\'', "''")) }
}

#[derive(Clone, Copy)]
pub enum Fix<'a> { Shift(Shift), Rename(&'a str), DropSheet, /** Ranges over all rows of a table, which has just grown. */ Grow { r0: u32, c0: u32, c1: u32, end: u32, n: u32 } }

/// Updates a formula after the sheet `target` changed. `home`: the formula is on that sheet.
/// Returns None when the formula does not need to change.
pub fn fix(s: &str, home: bool, target: &str, how: Fix) -> Option<String> {
    let toks = lex(s).ok()?;
    let mut out = String::new();
    let (mut last, mut i, mut changed) = (0, 0, false);
    while i < toks.len() {
        let start = toks[i].1.start;
        let named = match &toks[i].0 { Tok::Sheet(n) => { i += 1; Some(n.to_lowercase() == target.to_lowercase()) } _ => None };
        let Some((first, span)) = toks.get(i) else { break };
        let here = named.unwrap_or(home);
        // A range is three tokens: cell, colon, cell.
        let second = match (first, toks.get(i + 1), toks.get(i + 2)) {
            (Tok::Cell { .. }, Some((Tok::Colon, _)), Some((Tok::Cell { row, col }, sp))) => { i += 2; Some((*row, *col, sp.end)) }
            _ => None,
        };
        let end = second.map_or(span.end, |x| x.2);
        i += 1;
        if !here { continue; }
        let pair = |a: Axis, b: Axis, sh: &Shift| {
            let (lo, hi) = sh.span(a.at.min(b.at), a.at.max(b.at))?;
            let (x, y) = if a.at <= b.at { (lo, hi) } else { (hi, lo) };
            Some((Axis { at: x, ..a }, Axis { at: y, ..b }))
        };
        let (from, new) = match (how, first) {
            (Fix::Rename(n), _) if named.is_some() => (start, format!("{}!", quote_sheet(n)) + &s[span.start..end]),
            (Fix::DropSheet, _) if named.is_some() => (start, "#REF!".into()),
            (Fix::Shift(sh), Tok::Cell { row, col }) => {
                let text = match second {
                    None => sh.cell(row.at, col.at).map(|(r, c)| show(Axis { at: c, ..*col }, true) + &show(Axis { at: r, ..*row }, false)),
                    Some((r2, c2, _)) => {
                        if !if sh.rows { sh.covers(col.at, c2.at) } else { sh.covers(row.at, r2.at) } { continue; }
                        let to = if sh.rows { pair(*row, r2, &sh).map(|(a, b)| (a, *col, b, c2)) } else { pair(*col, c2, &sh).map(|(a, b)| (*row, a, r2, b)) };
                        to.map(|(r, c, r2, c2)| format!("{}{}:{}{}", show(c, true), show(r, false), show(c2, true), show(r2, false)))
                    }
                };
                (span.start, text.unwrap_or("#REF!".into()))
            }
            (Fix::Grow { r0, c0, c1, end: last, n }, Tok::Cell { row, col }) => {
                let Some((r2, c2, _)) = second else { continue };
                if r2.at != last || row.at < r0 || row.at > r0 + 1 || row.at >= last || col.at.min(c2.at) < c0 || col.at.max(c2.at) > c1 { continue; }
                (span.start, format!("{}{}:{}{}", show(*col, true), show(*row, false), show(c2, true), show(Axis { at: last + n, ..r2 }, false)))
            }
            (Fix::Shift(sh), Tok::Rows(a, b)) if sh.rows && sh.whole() => (span.start, pair(*a, *b, &sh).map_or("#REF!".into(), |(a, b)| format!("{}:{}", show(a, false), show(b, false)))),
            (Fix::Shift(sh), Tok::Cols(a, b)) if !sh.rows && sh.whole() => (span.start, pair(*a, *b, &sh).map_or("#REF!".into(), |(a, b)| format!("{}:{}", show(a, true), show(b, true)))),
            _ => continue,
        };
        changed |= s[from..end] != new;
        out.push_str(&s[last..from]);
        out.push_str(&new);
        last = end;
    }
    out.push_str(&s[last..]);
    changed.then_some(out)
}

/// Moves relative references by (dr, dc); `$` parts stay. Everything else is kept as typed.
pub fn shift(s: &str, dr: i64, dc: i64) -> String {
    let Ok(toks) = lex(s) else { return s.into() };
    let mv = |a: Axis, d: i64, max: u32| -> Option<Axis> {
        if a.abs { return Some(a); }
        let at = a.at as i64 + d;
        (0..max as i64).contains(&at).then_some(Axis { at: at as u32, abs: false })
    };
    let row = |a: Axis| show(a, false);
    let col = |a: Axis| show(a, true);
    let mut out = String::new();
    let mut last = 0;
    for (t, span) in toks {
        let new = match t {
            Tok::Cell { row: r, col: c } => mv(r, dr, MAX_ROWS).zip(mv(c, dc, MAX_COLS)).map(|(r, c)| col(c) + &row(r)),
            Tok::Cols(a, b) => mv(a, dc, MAX_COLS).zip(mv(b, dc, MAX_COLS)).map(|(a, b)| format!("{}:{}", col(a), col(b))),
            Tok::Rows(a, b) => mv(a, dr, MAX_ROWS).zip(mv(b, dr, MAX_ROWS)).map(|(a, b)| format!("{}:{}", row(a), row(b))),
            _ => continue,
        };
        out.push_str(&s[last..span.start]);
        out.push_str(new.as_deref().unwrap_or("#REF!"));
        last = span.end;
    }
    out.push_str(&s[last..]);
    out
}

/// Calls `f` for every cell area, name and function in the formula. A1# is given as the cell A1.
pub enum Part<'a> { Area(&'a Area), Name(&'a str), Func(&'a str) }
pub fn parts<'a>(e: &'a Expr, f: &mut impl FnMut(Part<'a>)) {
    match e {
        Expr::Area(a) | Expr::Spill(a) => f(Part::Area(a)),
        Expr::Name(n) => f(Part::Name(n)),
        Expr::Neg(a) | Expr::Percent(a) => parts(a, f),
        Expr::Bin(_, a, b) => { parts(a, f); parts(b, f); }
        Expr::Func(n, args) => { f(Part::Func(n)); args.iter().for_each(|a| parts(a, f)); }
        Expr::Call(x, args) => { parts(x, f); args.iter().for_each(|a| parts(a, f)); }
        _ => {}
    }
}

/// Functions newer than the xlsx format, which Excel stores with a prefix and does not recognise without it.
const NEW: &[&str] = &["ACOT", "AGGREGATE", "ARABIC", "BASE", "CEILING.MATH", "CONCAT", "COVARIANCE.P", "COVARIANCE.S", "DAYS", "DECIMAL", "FLOOR.MATH", "FORECAST.LINEAR", "FORMULATEXT", "IFNA", "IFS", "ISFORMULA", "ISOWEEKNUM", "LET", "MAXIFS", "MINIFS", "MODE.SNGL", "NORM.DIST", "NORM.INV", "NORM.S.DIST", "NORM.S.INV", "NUMBERVALUE", "PERCENTILE.EXC", "PERCENTILE.INC", "PERCENTRANK.INC", "QUARTILE.EXC", "QUARTILE.INC", "RANDARRAY", "RANK.AVG", "RANK.EQ", "SEQUENCE", "SHEET", "SHEETS", "SORTBY", "STDEV.P", "STDEV.S", "SWITCH", "TEXTAFTER", "TEXTBEFORE", "TEXTJOIN", "TEXTSPLIT", "UNICHAR", "UNICODE", "UNIQUE", "VAR.P", "VAR.S", "XLOOKUP", "XMATCH", "XOR", "TAKE", "DROP", "VSTACK", "HSTACK", "CHOOSECOLS", "CHOOSEROWS", "TOCOL", "TOROW",
    "LAMBDA", "MAP", "REDUCE", "SCAN", "BYROW", "BYCOL", "MAKEARRAY", "EXPAND", "WRAPROWS", "WRAPCOLS", "ARRAYTOTEXT", "VALUETOTEXT", "BINOM.DIST", "BINOM.INV", "NEGBINOM.DIST", "HYPGEOM.DIST", "POISSON.DIST", "EXPON.DIST", "WEIBULL.DIST", "LOGNORM.DIST", "GAMMA.DIST", "BETA.DIST",
    "T.DIST", "T.DIST.2T", "T.DIST.RT", "T.INV", "T.INV.2T", "T.TEST", "CHISQ.DIST", "CHISQ.DIST.RT", "CHISQ.INV", "CHISQ.INV.RT", "CHISQ.TEST", "F.DIST", "F.DIST.RT", "F.INV", "F.INV.RT", "CONFIDENCE.NORM", "CONFIDENCE.T", "GAMMA", "GAMMALN.PRECISE", "GAUSS", "PHI", "SKEW.P", "PERCENTRANK.EXC", "MODE.MULT", "Z.TEST", "COMBINA", "MUNIT", "COT", "CSC", "SEC", "BITAND", "BITOR", "BITXOR", "BITLSHIFT", "BITRSHIFT", "RRI", "PDURATION", "PERMUTATIONA", "CEILING.PRECISE", "FLOOR.PRECISE"];

/// The formula as Excel stores it in a file, without its "=".
pub fn to_file(s: &str) -> String {
    let Ok(toks) = lex(s) else { return s.into() };
    let mut out = String::new();
    let mut last = 0;
    let (mut locals, mut whole): (Vec<String>, Vec<String>) = Default::default();
    // LET stores its own names with a prefix as well, and so are functions given as a value.
    if let Ok(e) = parse(s) { let_names(&e, &mut locals); given(&e, &mut whole); }
    let mut put = |out: &mut String, at: usize, end: usize, new: &str| { out.push_str(&s[last..at]); out.push_str(new); last = end; };
    for (i, (t, span)) in toks.iter().enumerate() {
        match t {
            Tok::Ident(n) => {
                let up = n.to_ascii_uppercase();
                let call = matches!(toks.get(i + 1), Some((Tok::Open, _)));
                if call && (up == "FILTER" || up == "SORT") { put(&mut out, span.start, span.end, &format!("_xlfn._xlws.{up}")); }
                else if call && NEW.contains(&up.as_str()) { put(&mut out, span.start, span.end, &format!("_xlfn.{up}")); }
                else if locals.contains(&up) && !(call && crate::functions::spec(&up).is_some()) { put(&mut out, span.start, span.end, &format!("_xlpm.{n}")); }
                else if !call && whole.contains(&up) { put(&mut out, span.start, span.end, &format!("_xleta.{up}")); }
            }
            // The file format always separates arguments with commas.
            Tok::RowSep if !in_braces(&toks[..i]) => put(&mut out, span.start, span.end, ","),
            Tok::Hash => {
                let first = if i >= 2 && matches!(toks[i - 2].0, Tok::Sheet(_)) { i - 2 } else { i - 1 };
                let at = toks[first].1.start;
                put(&mut out, at, span.end, &format!("_xlfn.ANCHORARRAY({})", &s[at..span.start]));
            }
            _ => {}
        }
    }
    out.push_str(&s[last..]);
    out
}
fn in_braces(t: &[(Tok, Range<usize>)]) -> bool { t.iter().rev().find_map(|x| match x.0 { Tok::BraceOpen => Some(true), Tok::BraceClose => Some(false), _ => None }).unwrap_or(false) }
/// Functions handed to another one by name, as in BYROW(A1:C3,SUM).
fn given(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Func(n, args) => {
            if let ("MAP" | "REDUCE" | "SCAN" | "BYROW" | "BYCOL" | "MAKEARRAY", Some(Expr::Name(f))) = (n.as_str(), args.last()) { let f = f.to_ascii_uppercase(); if crate::functions::spec(&f).is_some() { out.push(f); } }
            args.iter().for_each(|a| given(a, out));
        }
        Expr::Neg(a) | Expr::Percent(a) => given(a, out),
        Expr::Bin(_, a, b) => { given(a, out); given(b, out); }
        Expr::Call(x, args) => { given(x, out); args.iter().for_each(|a| given(a, out)); }
        _ => {}
    }
}
fn let_names(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Func(n, args) => {
            if n == "LET" { for a in args.iter().step_by(2).take(args.len() / 2) { if let Expr::Name(n) = a { out.push(n.to_ascii_uppercase()); } } }
            if n == "LAMBDA" { for a in &args[..args.len().max(1) - 1] { if let Expr::Name(n) = a { out.push(n.to_ascii_uppercase()); } } }
            args.iter().for_each(|a| let_names(a, out));
        }
        Expr::Call(x, args) => { let_names(x, out); args.iter().for_each(|a| let_names(a, out)); }
        Expr::Neg(a) | Expr::Percent(a) => let_names(a, out),
        Expr::Bin(_, a, b) => { let_names(a, out); let_names(b, out); }
        _ => {}
    }
}

/// A formula from a file as a person would type it.
pub fn from_file(s: &str) -> String {
    if !s.contains("_xl") { return s.into(); }
    let mut s = s.replace("_xlfn._xlws.", "").replace("_xlfn.", "").replace("_xlws.", "").replace("_xlpm.", "").replace("_xleta.", "");
    while let Some(p) = s.find("ANCHORARRAY(") {
        let Some(end) = s[p..].find(')') else { break };
        let inner = s[p + 12..p + end].to_string();
        s.replace_range(p..p + end + 1, &format!("{inner}#"));
    }
    s
}

pub fn cell_name(r: u32, c: u32) -> String { format!("{}{}", col_name(c), r + 1) }

/// Puts the sheet's name in front of cells that have none, so that a name means the same everywhere.
pub fn qualify(s: &str, sheet: &str) -> String {
    let Ok(toks) = lex(s) else { return s.into() };
    let (mut out, mut last) = (String::new(), 0);
    for (i, (t, span)) in toks.iter().enumerate() {
        let part = i > 0 && matches!(toks[i - 1].0, Tok::Sheet(_)) || i > 1 && matches!(toks[i - 1].0, Tok::Colon) && matches!(toks[i - 2].0, Tok::Cell { .. });
        if part || !matches!(t, Tok::Cell { .. } | Tok::Cols(..) | Tok::Rows(..)) { continue; }
        out.push_str(&s[last..span.start]);
        out.push_str(&format!("{}!", quote_sheet(sheet)));
        last = span.start;
    }
    out.push_str(&s[last..]);
    out
}
