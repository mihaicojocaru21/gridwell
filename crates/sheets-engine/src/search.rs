//! Finding: text with its options, kinds of cells, and what a formula uses or is used by. Also a formula worked out step by step.
use crate::eval::{Cache, Ctx};
use crate::formula::{self, Area, Expr, Op, Part};
use crate::functions::spec;
use crate::value::{self, bool_str, full_number, ErrorKind, Value};
use crate::workbook::{Cell, Key, Rect, Workbook, MAX_COLS, MAX_ROWS};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Seek {
    pub case: bool, /** The whole cell has to match. */ pub whole: bool,
    /// formulas, values, notes, or empty for what was typed and what is shown.
    pub within: String,
    /// All sheets; or only these cells.
    pub all: bool, pub rect: Option<Rect>,
}
#[derive(Serialize)]
pub struct Found { pub sheet: usize, pub r: u32, pub c: u32, pub text: String, pub input: String }

/// Questions about a workbook that change nothing.
#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum Question {
    Find { text: String, #[serde(default)] how: Seek },
    /// `kinds` is any of number, text, bool and error.
    Special { rect: Rect, what: String, #[serde(default)] kinds: BTreeSet<String> },
    /// The cells a formula uses, or the formulas that use a cell; `deep` follows them on.
    Trace { r: u32, c: u32, back: bool, #[serde(default)] deep: bool },
    Evaluate { r: u32, c: u32, steps: u32 },
    Problems,
    /// The cells whose values do not meet their data validation.
    Invalid,
    /// The values of cells on any sheet, by the names of their sheets.
    Watch { cells: Vec<(String, u32, u32)> },
    Aim { text: String },
}

enum Pat { One(char), Any, Many }
/// Text with ? and * as in Excel; ~ makes the next one ordinary.
pub(crate) struct Finder { pats: Vec<Pat>, case: bool, whole: bool }
impl Finder {
    pub fn new(text: &str, how: &Seek) -> Finder {
        let (mut pats, mut it) = (Vec::new(), text.chars().peekable());
        while let Some(c) = it.next() {
            pats.push(match c { '~' if matches!(it.peek(), Some('*' | '?' | '~')) => Pat::One(it.next().unwrap()), '*' => Pat::Many, '?' => Pat::Any, c => Pat::One(c) });
        }
        Finder { pats, case: how.case, whole: how.whole }
    }
    fn same(&self, a: char, b: char) -> bool { a == b || !self.case && a.to_lowercase().eq(b.to_lowercase()) }
    /// Where the pattern from `p` on ends when it starts at `i`: as early as it can, though a * at the end takes everything.
    fn end(&self, s: &[char], mut i: usize, mut p: usize) -> Option<usize> {
        let mut back = None;
        loop {
            match self.pats.get(p) {
                None if !self.whole || i == s.len() => return Some(i),
                Some(Pat::Many) => { if p + 1 == self.pats.len() { return Some(s.len()); } p += 1; back = Some((i, p)); continue; }
                Some(Pat::Any) if i < s.len() => { i += 1; p += 1; continue; }
                Some(Pat::One(c)) if i < s.len() && self.same(*c, s[i]) => { i += 1; p += 1; continue; }
                _ => {}
            }
            let (from, at) = back?;
            if from >= s.len() { return None; }
            back = Some((from + 1, at));
            (i, p) = (from + 1, at);
        }
    }
    pub fn hits(&self, s: &str) -> bool {
        let s: Vec<char> = s.chars().collect();
        !self.pats.is_empty() && if self.whole { self.end(&s, 0, 0).is_some() } else { (0..=s.len()).any(|i| self.end(&s, i, 0).is_some()) }
    }
    /// The text with everything found replaced. None when there is nothing.
    pub fn replace(&self, s: &str, with: &str) -> Option<String> {
        if self.pats.is_empty() { return None; }
        let s: Vec<char> = s.chars().collect();
        let (mut out, mut i, mut hit) = (String::new(), 0, false);
        while i <= s.len() {
            match self.end(&s, i, 0).filter(|e| *e > i && (!self.whole || i == 0)) {
                Some(e) => { out.push_str(with); hit = true; i = e; }
                None => { if let Some(c) = s.get(i) { out.push(*c); } i += 1; }
            }
        }
        hit.then_some(out)
    }
}

/// A formula written out again, with the place of one part of it.
struct Writer<'a> { out: String, mark: Option<&'a Expr>, at: Option<(usize, usize)> }
impl Writer<'_> {
    fn put(&mut self, e: &Expr, tight: u8) {
        let start = self.out.chars().count();
        match e {
            Expr::Num(n) => self.out += &full_number(*n), Expr::Text(t) => { self.out.push('"'); self.out += &t.replace('"', "\"\""); self.out.push('"'); }
            Expr::Bool(b) => self.out += bool_str(*b), Expr::Err(e) => self.out += e.as_str(), Expr::Missing => {}
            Expr::Area(a) => self.area(a), Expr::Spill(a) => { self.area(a); self.out.push('#'); }
            Expr::Name(n) => self.out += n,
            Expr::Neg(x) => { self.out.push('-'); self.put(x, 6); }
            Expr::Percent(x) => { self.put(x, 7); self.out.push('%'); }
            Expr::Bin(op, a, b) => {
                let (sign, p) = match op { Op::Add => ("+", 3), Op::Sub => ("-", 3), Op::Mul => ("*", 4), Op::Div => ("/", 4), Op::Pow => ("^", 5), Op::Concat => ("&", 2), Op::Eq => ("=", 1), Op::Ne => ("<>", 1), Op::Lt => ("<", 1), Op::Le => ("<=", 1), Op::Gt => (">", 1), Op::Ge => (">=", 1) };
                if p < tight { self.out.push('('); }
                self.put(a, p); self.out += sign; self.put(b, p + 1);
                if p < tight { self.out.push(')'); }
            }
            Expr::Func(n, args) => { self.out += n; self.list(args); }
            Expr::Call(f, args) => { self.put(f, 9); self.list(args); }
            Expr::Array(w, items) => {
                self.out.push('{');
                for (i, x) in items.iter().enumerate() { if i > 0 { self.out.push(if i % w == 0 { ';' } else { ',' }); } self.put(x, 0); }
                self.out.push('}');
            }
        }
        if self.mark.is_some_and(|m| std::ptr::eq(m, e)) { self.at = Some((start, self.out.chars().count())); }
    }
    fn list(&mut self, args: &[Expr]) { self.out.push('('); for (i, a) in args.iter().enumerate() { if i > 0 { self.out.push(','); } self.put(a, 0); } self.out.push(')'); }
    fn area(&mut self, a: &Area) {
        if let Some(s) = &a.sheet { self.out += &formula::quote_sheet(s); self.out.push('!'); }
        self.out += &if a.r0 == a.r1 && a.c0 == a.c1 { formula::cell_name(a.r0, a.c0) } else { crate::xlsx::write_range(a.rect(), "") };
    }
}

/// The part of a formula that is worked out next. None when only a value is left.
fn next<'a>(e: &'a Expr, empty: &dyn Fn(&Area) -> bool) -> Option<&'a Expr> {
    let plain = |x: &Expr| matches!(x, Expr::Num(_) | Expr::Text(_) | Expr::Bool(_) | Expr::Err(_) | Expr::Missing | Expr::Array(..));
    match e {
        x if plain(x) => None,
        Expr::Area(_) | Expr::Spill(_) | Expr::Name(_) => Some(e),
        Expr::Neg(x) | Expr::Percent(x) => Some(operand(x, empty).unwrap_or(e)),
        Expr::Bin(_, a, b) => Some(operand(a, empty).or_else(|| operand(b, empty)).unwrap_or(e)),
        Expr::Func(n, args) => {
            let Some(s) = spec(n) else { return Some(e) };
            // Of these only the parts that are used are looked at; the others make names of their own.
            let first = match n.as_str() { "IF" | "IFS" | "IFERROR" | "IFNA" | "SWITCH" | "CHOOSE" => 1, "LET" | "LAMBDA" | "MAP" | "REDUCE" | "SCAN" | "BYROW" | "BYCOL" | "MAKEARRAY" | "ISFORMULA" | "FORMULATEXT" => 0, _ => args.len() };
            Some(args[..first.min(args.len())].iter().enumerate().find_map(|(i, x)| match x {
                Expr::Area(_) | Expr::Spill(_) if first == args.len() && (!s.single(i) || matches!(n.as_str(), "ISBLANK" | "CELL")) => None,
                x => operand(x, empty),
            }).unwrap_or(e))
        }
        _ => Some(e),
    }
}
fn operand<'a>(x: &'a Expr, empty: &dyn Fn(&Area) -> bool) -> Option<&'a Expr> { match x { Expr::Area(a) if a.r0 != a.r1 || a.c0 != a.c1 || empty(a) => None, x => next(x, empty) } }
fn swap(e: &mut Expr, what: *const Expr, with: &mut Option<Expr>) {
    if std::ptr::eq(e, what) { if let Some(x) = with.take() { *e = x; } return; }
    match e {
        Expr::Neg(x) | Expr::Percent(x) => swap(x, what, with),
        Expr::Bin(_, a, b) => { swap(a, what, with); swap(b, what, with); }
        Expr::Func(_, l) => l.iter_mut().for_each(|x| swap(x, what, with)),
        _ => {}
    }
}
fn constant(v: Value) -> Expr { match v { Value::Num(n) => Expr::Num(n), Value::Text(t) => Expr::Text(t), Value::Bool(b) => Expr::Bool(b), Value::Err(e) => Expr::Err(e), Value::Empty => Expr::Num(0.0) } }

/// Cells put together into areas: runs in a column, then runs of the same height side by side.
pub(crate) fn blocks(mut cells: Vec<(u32, u32)>) -> Vec<Rect> {
    cells.sort_unstable();
    let mut runs: Vec<Rect> = Vec::new();
    for (c, r) in cells { match runs.last_mut() { Some(l) if l.c0 == c && l.r1 + 1 == r => l.r1 = r, _ => runs.push(Rect { r0: r, c0: c, r1: r, c1: c }) } }
    runs.sort_unstable_by_key(|a| (a.r0, a.r1, a.c0));
    let mut out: Vec<Rect> = Vec::new();
    for a in runs { match out.last_mut() { Some(l) if (l.r0, l.r1, l.c1 + 1) == (a.r0, a.r1, a.c0) => l.c1 = a.c1, _ => out.push(a) } }
    out
}

impl Workbook {
    fn matches(&self, f: &Finder, how: &Seek, s: usize, (c, r): (u32, u32), x: Option<&Cell>) -> bool {
        let shown = |x: &Cell| value::display(&x.value, &x.fmt);
        match how.within.as_str() {
            "notes" => self.sheets[s].notes.get(&(c, r)).is_some_and(|n| f.hits(n)),
            "values" => x.is_some_and(|x| x.value != Value::Empty && f.hits(&shown(x))),
            "formulas" => x.is_some_and(|x| !x.input.is_empty() && f.hits(&x.input)),
            _ => x.is_some_and(|x| !x.input.is_empty() && (f.hits(&x.input) || f.hits(&shown(x)))),
        }
    }
    /// Cells with a text, sheet by sheet and row by row.
    pub fn seek(&self, sheet: usize, text: &str, how: &Seek) -> Vec<Found> {
        if text.is_empty() { return vec![]; }
        let (f, mut out) = (Finder::new(text, how), Vec::new());
        for (i, s) in self.sheets.iter().enumerate().filter(|(i, s)| if how.all { !s.concealed } else { *i == sheet }) {
            let mut hits: Vec<(u32, u32)> = if how.within == "notes" { s.notes.keys().copied().filter(|k| self.matches(&f, how, i, *k, None)).collect() } else { s.cells.iter().filter(|(k, x)| self.matches(&f, how, i, **k, Some(x))).map(|x| *x.0).collect() };
            hits.retain(|(c, r)| how.all || how.rect.is_none_or(|a| a.contains(*r, *c)));
            hits.sort_unstable_by_key(|k| (k.1, k.0));
            out.extend(hits.into_iter().map(|(c, r)| Found { sheet: i, r, c, text: if how.within == "notes" { s.notes[&(c, r)].clone() } else { self.display((i, r, c)) }, input: self.input((i, r, c)).into() }));
        }
        out
    }
    /// Replaces text in what was typed; returns how many cells changed, and on how many sheets protected cells were left out.
    pub fn substitute(&mut self, sheet: usize, text: &str, with: &str, how: &Seek, only: Option<(u32, u32)>) -> Result<(usize, usize), String> {
        self.check_sheet(sheet)?;
        if text.is_empty() { return Ok((0, 0)); }
        let how = Seek { within: "formulas".into(), ..how.clone() };
        let (f, mut edits, mut shut) = (Finder::new(text, &how), Vec::new(), 0);
        for (i, s) in self.sheets.iter().enumerate().filter(|(i, s)| if how.all && only.is_none() { !s.concealed } else { *i == sheet }) {
            let mut locked = false;
            for (&(c, r), x) in s.cells.iter().filter(|((c, r), _)| match only { Some(o) => o == (*r, *c), None => how.all || how.rect.is_none_or(|a| a.contains(*r, *c)) }) {
                let Some(new) = f.replace(&x.input, with) else { continue };
                if s.protected && !x.fmt.unlocked { locked = true; continue; }
                // A replacement that would break a formula is skipped.
                if let (Some(_), Some(n)) = (&x.formula, new.strip_prefix('=')) { if formula::parse(n).is_err() { continue; } }
                edits.push(((i, r, c), Some(Cell::from_input(&new, x.fmt.clone()))));
            }
            shut += usize::from(locked);
        }
        let n = edits.len();
        self.apply(edits)?;
        Ok((n, shut))
    }

    /// The cells of a kind inside `a`; one cell stands for the whole sheet, as in Excel.
    pub(crate) fn special(&self, s: usize, a: Rect, what: &str, kinds: &BTreeSet<String>) -> Result<Vec<Rect>, String> {
        let x = &self.sheets[s];
        let used = x.used().unwrap_or(Rect { r0: 0, c0: 0, r1: 0, c1: 0 });
        let single = a.rows() == 1 && a.cols() == 1;
        let area = if single { used } else { a };
        let within = Rect { r1: area.r1.min(used.r1), c1: area.c1.min(used.c1), ..area };
        let kind = |v: &Value| match v { Value::Num(_) => "number", Value::Text(_) => "text", Value::Bool(_) => "bool", Value::Err(_) => "error", Value::Empty => "" };
        let wanted = |v: &Value| kinds.is_empty() || kinds.contains(kind(v));
        let mut hits = Vec::new();
        match what {
            "constants" => x.each(within, &mut |r, c, x| if x.formula.is_none() && x.spilled.is_none() && x.value != Value::Empty && wanted(&x.value) { hits.push((c, r)); }),
            "formulas" => x.each(within, &mut |r, c, x| if x.formula.is_some() && wanted(&x.value) { hits.push((c, r)); }),
            "blanks" => {
                if within.r0 <= within.r1 && within.c0 <= within.c1 {
                    within.check_size()?;
                    let mut full = BTreeSet::new();
                    x.each(within, &mut |r, c, x| if x.value != Value::Empty || !x.input.is_empty() { full.insert((c, r)); });
                    for m in &x.merges { for r in m.r0..=m.r1 { for c in m.c0..=m.c1 { if (r, c) != (m.r0, m.c0) { full.insert((c, r)); } } } }
                    for c in within.c0..=within.c1 { for r in within.r0..=within.r1 { if !full.contains(&(c, r)) { hits.push((c, r)); } } }
                }
            }
            "visible" => {
                let runs = |lo: u32, hi: u32, hidden: &BTreeSet<u32>| { let mut out = Vec::new(); let mut at = lo; for h in hidden.range(lo..=hi) { if *h > at { out.push((at, h - 1)); } at = h + 1; } if at <= hi { out.push((at, hi)); } out };
                let (rows, cols) = (runs(area.r0, area.r1, &x.hidden), runs(area.c0, area.c1, &x.hidden_cols));
                let out: Vec<Rect> = rows.iter().flat_map(|(r0, r1)| cols.iter().map(move |(c0, c1)| Rect { r0: *r0, r1: *r1, c0: *c0, c1: *c1 })).collect();
                return fewest(out);
            }
            "last" => return Ok(vec![Rect { r0: used.r1, r1: used.r1, c0: used.c1, c1: used.c1 }]),
            "region" => return Ok(vec![self.region(s, a.r0, a.c0)]),
            "notes" => hits.extend(x.notes.keys().filter(|(c, r)| area.contains(*r, *c))),
            "links" => hits.extend(x.links.keys().filter(|(c, r)| area.contains(*r, *c))),
            "conds" | "checks" => {
                let all: Vec<Rect> = if what == "conds" { x.conds.iter().flat_map(|c| c.areas.clone()).collect() } else { x.checks.iter().flat_map(|c| c.areas.clone()).collect() };
                let mut out: Vec<Rect> = Vec::new();
                for b in all { let b = if single { b } else { Rect { r0: b.r0.max(a.r0), c0: b.c0.max(a.c0), r1: b.r1.min(a.r1), c1: b.c1.min(a.c1) } }; if b.r0 <= b.r1 && b.c0 <= b.c1 && !out.contains(&b) { out.push(b); } }
                return fewest(out);
            }
            "array" => { let k = (s, a.r0, a.c0); let from = self.cell(k).and_then(|x| x.spilled).map_or(k, |(c, r)| (s, r, c)); return self.spill_of(from).map(|r| vec![r]).ok_or("This cell is not part of a list made by a formula.".into()); }
            // What differs from the active cell's column in each row, or from its row in each column.
            "row_diff" | "col_diff" => for (_, r, c) in { within.check_size()?; within.keys(s) } {
                let (like, at) = if what == "row_diff" { ((s, r, a.c0), (r, a.c0)) } else { ((s, a.r0, c), (a.r0, c)) };
                let norm = |k: Key, at: (u32, u32)| self.cell(k).map(|x| if x.formula.is_some() { crate::workbook::moved(x, (k.1, k.2), at).input } else { format!("{:?}", x.value) }).unwrap_or_else(|| format!("{:?}", Value::Empty));
                if norm((s, r, c), at) != norm(like, at) { hits.push((c, r)); }
            },
            _ => return Err("That kind of cell is not known.".into()),
        }
        fewest(blocks(hits))
    }

    fn places(&self, s: usize, e: &Expr, depth: u32, out: &mut Vec<(usize, Rect)>) {
        let mut names = Vec::new();
        formula::parts(e, &mut |p| match p {
            Part::Area(a) => if let Some(i) = a.sheet.as_ref().map_or(Some(s), |n| self.sheet_index(n)) { let k = (i, a.rect()); if !out.contains(&k) { out.push(k); } },
            Part::Name(n) => names.push(n.to_string()), Part::Func(n) => if spec(n).is_none() { names.push(n.to_string()); },
        });
        if depth < 8 { for n in names { if let Some(e) = self.name_expr(&n, s) { self.places(s, &e, depth + 1, out); } } }
    }
    pub(crate) fn uses(&self, k: Key) -> Vec<(usize, Rect)> {
        let mut out = Vec::new();
        let Some(x) = self.cell(k) else { return out };
        if let Some(e) = &x.formula { self.places(k.0, e, 0, &mut out); }
        if let Some((c, r)) = x.spilled { out.push((k.0, Rect { r0: r, c0: c, r1: r, c1: c })); }
        out
    }
    fn used_by(&self, k: Key) -> Vec<Key> {
        let mut out = Vec::new();
        for (i, s) in self.sheets.iter().enumerate() { for (&(c, r), x) in &s.cells { if x.formula.is_some() && self.uses((i, r, c)).iter().any(|(j, a)| *j == k.0 && a.contains(k.1, k.2)) { out.push((i, r, c)); } } }
        out
    }
    /// Arrows from cells to the formulas that use them.
    fn trace(&self, k: Key, back: bool, deep: bool) -> Vec<((usize, Rect), Key)> {
        let (mut out, mut seen, mut todo) = (Vec::new(), BTreeSet::from([k]), vec![k]);
        while let Some(at) = todo.pop() {
            if back {
                for (s, a) in self.uses(at) {
                    out.push(((s, a), at));
                    if deep && out.len() < 2000 { for (_, r, c) in self.existing(s, a) { if self.cell((s, r, c)).is_some_and(|x| x.formula.is_some()) && seen.insert((s, r, c)) { todo.push((s, r, c)); } } }
                }
            } else {
                for f in self.used_by(at) { out.push(((at.0, Rect { r0: at.1, c0: at.2, r1: at.1, c1: at.2 }), f)); if deep && out.len() < 2000 && seen.insert(f) { todo.push(f); } }
            }
        }
        out
    }

    fn reduce(&self, k: Key, e: &Expr) -> Expr {
        let cache = Cache::default();
        let cx = Ctx::new(self, k.0, (k.1, k.2), crate::workbook::now_serial(), &cache);
        let v = cx.ev(e);
        match &v {
            v if !v.many() => constant(cx.one(v).unwrap_or_else(Value::Err)),
            v => match cx.grid(v) { Ok(g) if g.v.len() <= 500 => Expr::Array(g.w as usize, g.v.into_iter().map(constant).collect()), Ok(_) => constant(cx.one(&v.clone()).unwrap_or_else(Value::Err)), Err(e) => Expr::Err(e) },
        }
    }
    /// A formula after so many steps: its text, which part comes next, and whether it is finished.
    fn evaluate(&self, k: Key, steps: u32) -> Result<serde_json::Value, String> {
        let Some(e) = self.cell(k).and_then(|x| x.formula.clone()) else { return Err("Select a cell with a formula first.".into()) };
        let mut e = Expr::clone(&e);
        let empty = |a: &Area| a.sheet.as_ref().map_or(Some(k.0), |n| self.sheet_index(n)).is_some_and(|s| *self.value((s, a.r0, a.c0)) == Value::Empty);
        for _ in 0..steps.min(5000) {
            let Some(at) = next(&e, &empty) else { break };
            let ptr: *const Expr = at;
            let mut new = Some(self.branch(k, at).unwrap_or_else(|| self.reduce(k, at)));
            swap(&mut e, ptr, &mut new);
        }
        let mark = next(&e, &empty);
        let mut w = Writer { out: String::new(), mark, at: None };
        w.put(&e, 0);
        let refers = match mark { Some(Expr::Area(a)) if a.r0 == a.r1 && a.c0 == a.c1 => { let s = a.sheet.as_ref().map_or(Some(k.0), |n| self.sheet_index(n)); s.map(|s| self.input((s, a.r0, a.c0)).to_string()) } _ => None };
        Ok(json!({ "text": w.out, "next": w.at, "done": mark.is_none(), "from": refers, "shown": self.display(k) }))
    }
    /// The part that IF and the like choose, once their test is known.
    fn branch(&self, _k: Key, e: &Expr) -> Option<Expr> {
        let Expr::Func(n, args) = e else { return None };
        match (n.as_str(), args.first()?) {
            ("IF", Expr::Bool(b)) => Some(args.get(if *b { 1 } else { 2 }).cloned().unwrap_or(Expr::Bool(false))),
            ("IF", Expr::Num(x)) => Some(args.get(if *x != 0.0 { 1 } else { 2 }).cloned().unwrap_or(Expr::Bool(false))),
            ("IFERROR", x) => match x { Expr::Err(_) => args.get(1).cloned(), Expr::Num(_) | Expr::Text(_) | Expr::Bool(_) => Some(x.clone()), _ => None },
            ("IFS", Expr::Bool(b)) => Some(if *b { args.get(1)?.clone() } else if args.len() > 2 { Expr::Func(n.clone(), args[2..].to_vec()) } else { Expr::Err(ErrorKind::NA) }),
            ("CHOOSE", Expr::Num(i)) if *i >= 1.0 => args.get(*i as usize).cloned(),
            _ => None,
        }.filter(|x| *x != Expr::Missing)
    }

    /// Cells that look wrong, as Excel's error checking finds them.
    fn problems(&self, s: usize) -> Vec<serde_json::Value> {
        let x = &self.sheets[s];
        let mut out = Vec::new();
        let like = |r: u32, c: u32, r2: Option<u32>, c2: Option<u32>| { let (r2, c2) = (r2?, c2?); let y = x.cells.get(&(c2, r2)).filter(|y| y.formula.is_some())?; Some(crate::workbook::moved(y, (r2, c2), (r, c)).input) };
        for (&(c, r), y) in &x.cells {
            let mut say = |kind: &str, text: String| out.push((r, c, kind.to_string(), text));
            match &y.value {
                Value::Err(e) if y.spilled.is_none() => { say("error", crate::extras::explain(*e).into()); continue; }
                Value::Text(t) if y.formula.is_none() && y.spilled.is_none() && value::parse_number(t).is_some_and(|n| n.0.is_finite()) && t.trim().bytes().any(|b| b.is_ascii_digit()) && !t.contains(['/', ':']) => { say("text", "The number in this cell is stored as text.".into()); continue; }
                _ => {}
            }
            if y.formula.is_none() { continue; }
            // The cells on both sides have the same formula, and this one another.
            let sides = [(like(r, c, r.checked_sub(1), Some(c)), like(r, c, Some(r + 1), Some(c))), (like(r, c, Some(r), c.checked_sub(1)), like(r, c, Some(r), Some(c + 1)))];
            if let Some(f) = sides.iter().find_map(|(a, b)| a.as_ref().filter(|a| Some(*a) == b.as_ref() && **a != y.input)) { if !sides.iter().any(|(a, b)| a.as_deref() == Some(&y.input) || b.as_deref() == Some(&y.input)) { say("differs", format!("The formula differs from those next to it, which would be {f} here.")); continue; } }
            // A sum that stops one short.
            if let Some(Expr::Func(n, args)) = y.formula.as_deref() { if let ([Expr::Area(a)], "SUM" | "AVERAGE" | "MIN" | "MAX" | "COUNT") = (&args[..], n.as_str()) { if a.sheet.is_none() {
                let num = |r: Option<u32>, c: Option<u32>| r.zip(c).filter(|k| *k != (r.unwrap_or(0).max(MAX_ROWS), 0)).and_then(|(r, c)| x.cells.get(&(c, r))).is_some_and(|z| z.formula.is_none() && matches!(z.value, Value::Num(_)) && !z.fmt.is_date());
                let missed = if a.c0 == a.c1 && a.c0 == c && a.r0 != a.r1 { num(a.r0.checked_sub(1), Some(c)) || a.r1 + 1 < r && num(Some(a.r1 + 1), Some(c)) } else if a.r0 == a.r1 && a.r0 == r && a.c0 != a.c1 { num(Some(r), a.c0.checked_sub(1)) || a.c1 + 1 < c && num(Some(r), Some(a.c1 + 1)) } else { false };
                if missed { say("omits", "The formula leaves out numbers right next to its range.".into()); }
            } } }
        }
        out.sort();
        out.into_iter().take(2000).map(|(r, c, kind, text)| json!({ "r": r, "c": c, "kind": kind, "text": text, "input": self.input((s, r, c)) })).collect()
    }

    pub fn ask(&self, sheet: usize, q: Question) -> Result<serde_json::Value, String> {
        self.check_sheet(sheet)?;
        Ok(match q {
            Question::Find { text, how } => json!(self.seek(sheet, &text, &how)),
            Question::Special { rect, what, kinds } => { rect.check()?; let l = self.special(sheet, rect, &what, &kinds)?; if l.is_empty() { return Err("No such cells were found.".into()); } json!(l) }
            Question::Trace { r, c, back, deep } => json!(self.trace((sheet, r, c), back, deep).into_iter().map(|((s, a), (t, r, c))| json!({ "from": s, "area": a, "to": t, "r": r, "c": c })).collect::<Vec<_>>()),
            Question::Evaluate { r, c, steps } => self.evaluate((sheet, r, c), steps)?,
            Question::Problems => json!(self.problems(sheet)),
            Question::Invalid => {
                let mut l = BTreeSet::new();
                for a in self.sheets[sheet].checks.iter().flat_map(|c| &c.areas) { self.sheets[sheet].each(*a, &mut |r, c, x| if l.len() < 255 && !x.input.is_empty() && self.refuses((sheet, r, c), &x.input).is_some() { l.insert((r, c)); }); }
                json!(l)
            }
            Question::Watch { cells } => json!(cells.into_iter().map(|(n, r, c)| self.sheet_index(&n).filter(|_| r < MAX_ROWS && c < MAX_COLS).map(|s| json!({ "value": self.display((s, r, c)), "formula": self.cell((s, r, c)).filter(|x| x.formula.is_some()).map(|x| x.input.clone()) }))).collect::<Vec<_>>()),
            Question::Aim { text } => match formula::parse(text.trim().trim_start_matches('=')) {
                Ok(Expr::Area(a)) => { let s = a.sheet.as_ref().map_or(Some(sheet), |n| self.sheet_index(n)).ok_or("There is no such sheet.")?; json!({ "sheet": s, "rect": a.rect() }) }
                Ok(Expr::Name(n)) => match self.name_expr(&n, sheet).as_deref() { Some(Expr::Area(a)) => { let s = a.sheet.as_ref().map_or(Some(sheet), |n| self.sheet_index(n)).ok_or("There is no such sheet.")?; json!({ "sheet": s, "rect": a.rect() }) } _ => return Err("That is not a cell, a range or a name.".into()) },
                _ => return Err("That is not a cell, a range or a name.".into()),
            },
        })
    }
}
fn fewest(l: Vec<Rect>) -> Result<Vec<Rect>, String> { if l.len() > 4000 { Err("There are too many separate areas. Select fewer cells first.".into()) } else { Ok(l) } }
