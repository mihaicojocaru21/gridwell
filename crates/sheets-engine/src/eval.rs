//! Evaluates a parsed formula against a workbook. The functions themselves are in functions.rs.
use crate::formula::{Area, Expr, Op};
use crate::functions::{spec, Kind};
use crate::value::{bool_str, full_number, general_number, parse_number, ErrorKind, Value};
use crate::workbook::{Hasher, Rect, Workbook, MAX_ROWS, MAX_COLS};
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;
use ErrorKind::{Div0, Name, Num as NumErr, Ref, NA};

pub(crate) type R<T> = Result<T, ErrorKind>;

/// A block of values, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid { pub h: u32, pub w: u32, pub v: Vec<Value> }
impl Grid {
    pub fn at(&self, r: u32, c: u32) -> &Value { &self.v[(r * self.w + c) as usize] }
    pub fn one(v: Value) -> Grid { Grid { h: 1, w: 1, v: vec![v] } }
    pub fn flip(&self) -> Grid { Grid { h: self.w, w: self.h, v: (0..self.w).flat_map(|c| (0..self.h).map(move |r| (r, c))).map(|(r, c)| self.at(r, c).clone()).collect() } }
    pub fn rows(&self) -> std::slice::Chunks<'_, Value> { self.v.chunks(self.w.max(1) as usize) }
    pub fn from_rows(rows: Vec<Vec<Value>>) -> R<Grid> {
        let (h, w) = (rows.len() as u32, rows.iter().map(Vec::len).max().unwrap_or(0) as u32);
        if h == 0 || w == 0 { return Err(ErrorKind::Calc); }
        Ok(Grid { h, w, v: rows.into_iter().flat_map(|mut r| { r.resize(w as usize, Value::Err(NA)); r }).collect() })
    }
}

/// What part of a formula gives: a value, cells, or values that are not in cells.
#[derive(Clone, Debug)]
pub enum Val { One(Value), Area(usize, Rect), Grid(Grid), Fn(Rc<Lambda>) }
/// A function made by LAMBDA, with the names that were known where it was made; or one of the ordinary functions, given by its name.
#[derive(Debug)]
pub struct Lambda { names: Vec<String>, body: Expr, scope: Vec<(String, Val)>, plain: Option<String> }
impl Val {
    pub fn size(&self) -> (u32, u32) { match self { Val::One(_) | Val::Fn(_) => (1, 1), Val::Area(_, a) => (a.rows(), a.cols()), Val::Grid(g) => (g.h, g.w) } }
    pub fn many(&self) -> bool { self.size() != (1, 1) }
}
impl From<R<Value>> for Val { fn from(r: R<Value>) -> Val { Val::One(r.unwrap_or_else(Value::Err)) } }

/// Positions of values in a column that many formulas look things up in, kept during one recalculation.
#[derive(Default)]
pub struct Cache { lines: RefCell<HashMap<(usize, u32, u32, u32, u32), (u32, Option<Rc<Lines>>), Hasher>>, pub seed: Cell<u64> }
type Lines = HashMap<Look, u32>;
#[derive(PartialEq, Eq, Hash)]
enum Look { Num(u64), Text(String), Bool(bool) }
fn look(v: &Value) -> Option<Look> {
    Some(match v { Value::Num(n) => Look::Num((n + 0.0).to_bits()), Value::Text(s) => Look::Text(s.to_lowercase()), Value::Bool(b) => Look::Bool(*b), _ => return None })
}

pub struct Ctx<'a> {
    pub wb: &'a Workbook, pub sheet: usize, pub at: (u32, u32), pub now: f64, pub cache: &'a Cache,
    /// Set when a calculation ran over several cells at once; Excel has to be told so in the file.
    pub arrayed: Cell<bool>,
    pub scope: RefCell<Vec<(String, Val)>>, pub depth: Cell<u32>, pub calls: Cell<u32>,
}

pub(crate) fn finite(n: f64) -> R<Value> { if n.is_finite() { Ok(Value::Num(n)) } else { Err(NumErr) } }

pub(crate) fn to_num(v: &Value) -> R<f64> {
    match v {
        Value::Empty => Ok(0.0),
        Value::Num(n) => Ok(*n),
        Value::Bool(b) => Ok(f64::from(u8::from(*b))),
        Value::Text(s) => parse_number(s).map(|n| n.0).ok_or(ErrorKind::Value),
        Value::Err(e) => Err(*e),
    }
}
pub(crate) fn to_text(v: &Value) -> R<String> {
    Ok(match v {
        Value::Empty => String::new(),
        Value::Num(n) => {
            // Hides binary rounding noise: 0.1+0.2 joins as "0.3".
            let short = general_number(*n);
            if short.parse() == Ok(*n) { short } else { full_number(format!("{n:.14e}").parse().unwrap_or(*n)) }
        }
        Value::Bool(b) => bool_str(*b).into(),
        Value::Text(s) => s.clone(),
        Value::Err(e) => return Err(*e),
    })
}
pub(crate) fn to_bool(v: &Value) -> R<bool> {
    match v {
        Value::Text(s) if s.eq_ignore_ascii_case("true") => Ok(true),
        Value::Text(s) if s.eq_ignore_ascii_case("false") => Ok(false),
        Value::Text(_) => Err(ErrorKind::Value),
        _ => to_num(v).map(|n| n != 0.0),
    }
}

/// Orders values as Excel does: numbers, then text (ignoring case), then booleans.
pub(crate) fn compare(a: &Value, b: &Value) -> Ordering {
    let blank_as = |other: &Value| match other {
        Value::Text(_) => Value::Text(String::new()),
        Value::Bool(_) => Value::Bool(false),
        _ => Value::Num(0.0),
    };
    let rank = |v: &Value| match v { Value::Text(_) => 1, Value::Bool(_) => 2, _ => 0 };
    match (a, b) {
        (Value::Empty, Value::Empty) => Ordering::Equal,
        (Value::Empty, _) => compare(&blank_as(b), b),
        (_, Value::Empty) => compare(a, &blank_as(a)),
        (Value::Num(x), Value::Num(y)) => {
            // Equal to about 15 digits counts as equal, so 0.1+0.2=0.3 is TRUE.
            if (x - y).abs() <= x.abs().max(y.abs()) * 5e-16 { Ordering::Equal } else { x.total_cmp(y) }
        }
        (Value::Text(x), Value::Text(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        _ => rank(a).cmp(&rank(b)),
    }
}

/// Rounds half away from zero, working on the decimal digits a person sees.
pub(crate) fn round_to(n: f64, places: f64, mode: Ordering) -> R<Value> {
    let p = places.trunc().clamp(-300.0, 300.0) as i32;
    let scale = 10f64.powi(p.abs());
    let scaled = if p >= 0 { n * scale } else { n / scale };
    if !scaled.is_finite() { return finite(n); }
    let clean: f64 = format!("{scaled:.14e}").parse().unwrap_or(scaled);
    let r = match mode {
        Ordering::Less => clean.trunc(),
        Ordering::Equal => clean.round(),
        Ordering::Greater => clean.abs().ceil().copysign(clean),
    };
    finite(if p >= 0 { r / scale } else { r * scale })
}

/// Case-insensitive match with * and ?; ~ makes the next character literal.
pub(crate) fn wildcard(pattern: &str, text: &str) -> bool {
    #[derive(PartialEq)]
    enum P { Any, One, Ch(char) }
    let mut pat = Vec::new();
    let lower = pattern.to_lowercase();
    let mut it = lower.chars().peekable();
    while let Some(c) = it.next() {
        pat.push(match c {
            '*' => P::Any,
            '?' => P::One,
            '~' if matches!(it.peek(), Some('*' | '?' | '~')) => P::Ch(it.next().unwrap()),
            c => P::Ch(c),
        });
    }
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut p, mut i, mut star) = (0, 0, None);
    while i < t.len() {
        match pat.get(p) {
            Some(P::Any) => { star = Some((p, i)); p += 1; }
            Some(P::One) => { p += 1; i += 1; }
            Some(P::Ch(c)) if *c == t[i] => { p += 1; i += 1; }
            _ => match star {
                Some((sp, si)) => { p = sp + 1; i = si + 1; star = Some((sp, si + 1)); }
                None => return false,
            },
        }
    }
    pat[p..].iter().all(|x| *x == P::Any)
}

/// A condition such as 5, "yes", ">=10" or "a*", as used by SUMIF and COUNTIF.
pub(crate) struct Criterion { op: Op, value: Value }
impl Criterion {
    pub fn new(v: Value) -> Self {
        let Value::Text(s) = &v else { return Self { op: Op::Eq, value: if v == Value::Empty { Value::Num(0.0) } else { v } } };
        let (op, rest) = [("<>", Op::Ne), ("<=", Op::Le), (">=", Op::Ge), ("<", Op::Lt), (">", Op::Gt), ("=", Op::Eq)]
            .into_iter().find_map(|(p, op)| s.strip_prefix(p).map(|r| (op, r))).unwrap_or((Op::Eq, s));
        let value = match parse_number(rest) {
            Some((n, _)) => Value::Num(n),
            None if rest.eq_ignore_ascii_case("true") => Value::Bool(true),
            None if rest.eq_ignore_ascii_case("false") => Value::Bool(false),
            None => Value::Text(rest.into()),
        };
        Self { op, value }
    }
    pub fn matches(&self, v: &Value) -> bool {
        let equal = || match (&self.value, v) {
            (Value::Text(p), Value::Text(t)) => wildcard(p, t),
            (Value::Text(p), Value::Empty) => p.is_empty(),
            (Value::Num(_), Value::Text(t)) => parse_number(t).is_some_and(|n| compare(&self.value, &Value::Num(n.0)).is_eq()),
            (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b) && compare(a, b).is_eq(),
        };
        match self.op {
            Op::Eq => equal(),
            Op::Ne => !equal(),
            _ => std::mem::discriminant(&self.value) == std::mem::discriminant(v) && holds(self.op, compare(v, &self.value)),
        }
    }
}

pub(crate) fn holds(op: Op, o: Ordering) -> bool {
    match op {
        Op::Eq => o.is_eq(), Op::Ne => o.is_ne(), Op::Lt => o.is_lt(),
        Op::Le => o.is_le(), Op::Gt => o.is_gt(), _ => o.is_ge(),
    }
}

impl<'a> Ctx<'a> {
    pub fn new(wb: &'a Workbook, sheet: usize, at: (u32, u32), now: f64, cache: &'a Cache) -> Self {
        Ctx { wb, sheet, at, now, cache, arrayed: Cell::new(false), scope: RefCell::default(), depth: Cell::new(0), calls: Cell::new(0) }
    }
    /// The value for the cell, or a block of them that goes into the cells around it as well.
    pub fn run(&self, e: &Expr) -> Val {
        // Cells written on their own have never been read as a list here; SORT, FILTER or A1:A3*1 are.
        if matches!(e, Expr::Area(a) if !a.is_single()) { return Val::One(Value::Err(ErrorKind::Value)); }
        let full = |v: Value| if v == Value::Empty { Value::Num(0.0) } else { v };
        match self.ev(e) {
            v if !v.many() => Val::One(self.one(&v).map_or_else(Value::Err, full)),
            v => match self.grid(&v) {
                Ok(mut g) => { for x in &mut g.v { if *x == Value::Empty { *x = Value::Num(0.0); } } Val::Grid(g) }
                Err(e) => Val::One(Value::Err(e)),
            },
        }
    }

    fn sheet_of(&self, a: &Area) -> R<usize> {
        a.sheet.as_ref().map_or(Ok(self.sheet), |n| self.wb.sheet_index(n).ok_or(Ref))
    }
    pub fn at(&self, sheet: usize, r: u32, c: u32) -> R<Value> {
        match self.wb.value((sheet, r, c)) { Value::Err(e) => Err(*e), v => Ok(v.clone()) }
    }

    pub fn ev(&self, e: &Expr) -> Val {
        match e {
            Expr::Num(n) => Val::One(Value::Num(*n)),
            Expr::Text(s) => Val::One(Value::Text(s.clone())),
            Expr::Bool(b) => Val::One(Value::Bool(*b)),
            Expr::Err(e) => Val::One(Value::Err(*e)),
            Expr::Missing => Val::One(Value::Empty),
            Expr::Area(_) | Expr::Spill(_) | Expr::Array(..) => self.cells_of(e),
            Expr::Name(n) => self.name(n),
            Expr::Neg(a) | Expr::Percent(a) => self.one_sided(matches!(e, Expr::Neg(_)), a),
            Expr::Bin(op, a, b) => self.two_sided(*op, a, b),
            Expr::Func(name, args) => self.func(name, args),
            Expr::Call(f, args) => { let f = self.ev(f); let v = args.iter().map(|a| self.ev(a)).collect(); self.apply(&f, v) }
        }
    }

    /// Calls a function made by LAMBDA.
    #[inline(never)]
    pub fn apply(&self, f: &Val, args: Vec<Val>) -> Val {
        let err = |e| Val::One(Value::Err(e));
        let f = match f { Val::Fn(f) => f.clone(), Val::One(Value::Err(e)) => return err(*e), _ => return err(ErrorKind::Value) };
        if let Some(n) = &f.plain { return match spec(n) { Some(s) if args.len() >= s.min && args.len() <= s.max => self.call(n, &args).unwrap_or_else(err), _ => err(ErrorKind::Value) }; }
        if args.len() != f.names.len() { return err(ErrorKind::Value); }
        self.arrayed.set(true);
        // A function that calls itself without an end.
        if self.calls.get() > 150 { return err(NumErr); }
        self.calls.set(self.calls.get() + 1);
        let mut inner = f.scope.clone();
        inner.extend(f.names.iter().cloned().zip(args));
        let before = self.scope.replace(inner);
        let v = self.ev(&f.body);
        self.scope.replace(before);
        self.calls.set(self.calls.get() - 1);
        v
    }
    /// One value for each call; a result with several values cannot go into one place.
    fn apply_one(&self, f: &Val, args: Vec<Val>) -> Value { let v = self.apply(f, args); if v.many() || matches!(v, Val::Fn(_)) { return Value::Err(ErrorKind::Calc); } self.one(&v).unwrap_or_else(Value::Err) }

    #[inline(never)]
    fn lambdas(&self, name: &str, args: &[Expr]) -> R<Val> {
        if name == "LAMBDA" {
            let names = args[..args.len() - 1].iter().map(|a| if let Expr::Name(n) = a { Ok(n.clone()) } else { Err(ErrorKind::Value) }).collect::<R<Vec<_>>>()?;
            return Ok(Val::Fn(Rc::new(Lambda { names, body: args[args.len() - 1].clone(), scope: self.scope.borrow().clone(), plain: None })));
        }
        let f = self.ev(&args[args.len() - 1]);
        if name == "MAKEARRAY" {
            let (h, w) = (self.num(&self.ev(&args[0]))?.trunc(), self.num(&self.ev(&args[1]))?.trunc());
            if h < 1.0 || w < 1.0 || h * w > 1e6 { return Err(ErrorKind::Value); }
            let (h, w) = (h as u32, w as u32);
            return Ok(Val::Grid(Grid { h, w, v: (0..h).flat_map(|r| (0..w).map(move |c| (r, c))).map(|(r, c)| self.apply_one(&f, vec![Val::One(Value::Num(f64::from(r + 1))), Val::One(Value::Num(f64::from(c + 1)))])).collect() }));
        }
        match name {
            "MAP" => {
                let g = args[..args.len() - 1].iter().map(|a| self.grid(&self.ev(a))).collect::<R<Vec<_>>>()?;
                let (h, w) = (g.iter().map(|g| g.h).max().unwrap_or(1), g.iter().map(|g| g.w).max().unwrap_or(1));
                Ok(Val::Grid(Grid { h, w, v: (0..h).flat_map(|r| (0..w).map(move |c| (r, c))).map(|(r, c)| self.apply_one(&f, g.iter().map(|g| Val::One(if r < g.h && c < g.w { g.at(r, c).clone() } else { Value::Err(NA) })).collect())).collect() }))
            }
            "REDUCE" | "SCAN" => {
                let (first, list) = if args.len() == 3 { (Some(self.ev(&args[0])), self.ev(&args[1])) } else { (None, self.ev(&args[0])) };
                let g = self.grid(&list)?;
                let (mut now, mut out) = (first, Vec::new());
                for x in &g.v {
                    now = Some(match now { None => Val::One(x.clone()), Some(a) => self.apply(&f, vec![a, Val::One(x.clone())]) });
                    if name == "SCAN" { out.push(now.as_ref().map(|v| if v.many() { Value::Err(ErrorKind::Calc) } else { self.one(v).unwrap_or_else(Value::Err) }).unwrap()); }
                }
                Ok(if name == "SCAN" { Val::Grid(Grid { h: g.h, w: g.w, v: out }) } else { now.unwrap_or(Val::One(Value::Err(ErrorKind::Calc))) })
            }
            _ => {
                let g = self.grid(&self.ev(&args[0]))?;
                let rows = name == "BYROW";
                let t = if rows { g } else { g.flip() };
                let v: Vec<Value> = t.rows().map(|r| self.apply_one(&f, vec![Val::Grid(if rows { Grid { h: 1, w: t.w, v: r.to_vec() } } else { Grid { h: t.w, w: 1, v: r.to_vec() } })])).collect();
                Ok(Val::Grid(if rows { Grid { h: t.h, w: 1, v } } else { Grid { h: 1, w: t.h, v } }))
            }
        }
    }

    // Kept apart from `ev`, whose stack space counts once for every level of a deep formula.
    #[inline(never)]
    fn one_sided(&self, minus: bool, a: &Expr) -> Val { let v = self.ev(a); self.lift(&[v], &|v| Ok(Value::Num(if minus { -to_num(&v[0])? } else { to_num(&v[0])? / 100.0 }))) }
    #[inline(never)]
    fn two_sided(&self, op: Op, a: &Expr, b: &Expr) -> Val {
        // 1+2+3+... leans to the left; going down it in a loop keeps long sums off the stack.
        let (mut first, mut rest) = (a, vec![(op, b)]);
        while let Expr::Bin(op, a, b) = first { rest.push((*op, b)); first = a; }
        let mut v = self.ev(first);
        for (op, b) in rest.into_iter().rev() { v = self.lift(&[v, self.ev(b)], &|v| binary(op, &v[0], &v[1])); }
        v
    }
    #[inline(never)]
    fn cells_of(&self, e: &Expr) -> Val {
        match e {
            Expr::Area(a) => match self.sheet_of(a) { Ok(s) => Val::Area(s, a.rect()), Err(e) => Val::One(Value::Err(e)) },
            Expr::Spill(a) => match self.sheet_of(a).map(|s| (s, self.wb.spill_of((s, a.r0, a.c0)))) { Ok((s, Some(r))) => Val::Area(s, r), Ok(_) => Val::One(Value::Err(Ref)), Err(e) => Val::One(Value::Err(e)) },
            Expr::Array(w, items) => Val::Grid(Grid { h: (items.len() / w) as u32, w: *w as u32, v: items.iter().map(|x| self.one(&self.ev(x)).unwrap_or_else(Value::Err)).collect() }),
            _ => Val::One(Value::Empty),
        }
    }

    fn name(&self, n: &str) -> Val {
        if let Some(v) = self.scope.borrow().iter().rev().find(|x| x.0.eq_ignore_ascii_case(n)) { return v.1.clone(); }
        let Some(e) = self.wb.name_expr(n, self.sheet) else {
            // The name of a function stands for that function, as in BYROW(A1:C3,SUM).
            let up = n.to_ascii_uppercase();
            if spec(&up).is_some_and(|s| s.kind == Kind::Plain) { return Val::Fn(Rc::new(Lambda { names: vec![], body: Expr::Missing, scope: vec![], plain: Some(up) })); }
            return Val::One(Value::Err(Name))
        };
        // A name can stand for another name, but not for itself.
        if self.depth.get() > 8 { return Val::One(Value::Err(ErrorKind::Circular)); }
        self.depth.set(self.depth.get() + 1);
        let v = self.ev(&e);
        self.depth.set(self.depth.get() - 1);
        v
    }

    /// One value out of a result. Several cells where one is needed are an error.
    pub fn one(&self, v: &Val) -> R<Value> {
        match v {
            Val::One(Value::Err(e)) => Err(*e),
            Val::One(v) => Ok(v.clone()),
            Val::Fn(_) => Err(ErrorKind::Calc),
            Val::Area(s, a) if a.rows() == 1 && a.cols() == 1 => self.at(*s, a.r0, a.c0),
            Val::Grid(g) if g.v.len() == 1 => match &g.v[0] { Value::Err(e) => Err(*e), v => Ok(v.clone()) },
            _ => Err(ErrorKind::Value),
        }
    }
    pub fn num(&self, v: &Val) -> R<f64> { to_num(&self.one(v)?) }
    pub fn text(&self, v: &Val) -> R<String> { to_text(&self.one(v)?) }
    pub fn bool(&self, v: &Val) -> R<bool> { to_bool(&self.one(v)?) }
    /// An optional number. A skipped argument, as in F(1,,2), counts as not given.
    pub fn num_or(&self, v: Option<&Val>, default: f64) -> R<f64> {
        match v { None | Some(Val::One(Value::Empty)) => Ok(default), Some(v) => self.num(v) }
    }

    /// Whole columns and rows end where the sheet does.
    pub fn trim(&self, s: usize, mut a: Rect) -> Rect {
        if a.rows() > 5000 || a.cols() > 500 {
            let u = self.wb.extent(s);
            if a.r1 == MAX_ROWS - 1 || a.rows() > 5000 { a.r1 = a.r1.min(u.0.max(a.r0)); }
            if a.c1 == MAX_COLS - 1 || a.cols() > 500 { a.c1 = a.c1.min(u.1.max(a.c0)); }
        }
        a
    }
    pub fn grid(&self, v: &Val) -> R<Grid> {
        match v {
            Val::One(Value::Err(e)) => Err(*e),
            Val::One(v) => Ok(Grid::one(v.clone())),
            Val::Grid(g) => Ok(g.clone()),
            Val::Fn(_) => Err(ErrorKind::Calc),
            Val::Area(s, a) => {
                let a = self.trim(*s, *a);
                if u64::from(a.rows()) * u64::from(a.cols()) > 4_000_000 { return Err(NumErr); }
                let mut g = Grid { h: a.rows(), w: a.cols(), v: vec![Value::Empty; (a.rows() * a.cols()) as usize] };
                self.wb.for_each_in(*s, a, |(r, c), v| g.v[((r - a.r0) * g.w + c - a.c0) as usize] = v.clone());
                Ok(g)
            }
        }
    }

    /// Runs `f` on single values; when an argument has many, on each of them in turn.
    pub fn lift(&self, args: &[Val], f: &dyn Fn(&[Value]) -> R<Value>) -> Val {
        let single = |v: &Val| match v { Val::One(v) => v.clone(), v => self.one(v).unwrap_or_else(Value::Err) };
        let run = |v: &[Value]| match v.iter().find_map(|v| if let Value::Err(e) = v { Some(*e) } else { None }) { Some(e) => Err(e), None => f(v) };
        if !args.iter().any(Val::many) { return run(&args.iter().map(single).collect::<Vec<_>>()).into(); }
        self.each(args, |v| run(v).unwrap_or_else(Value::Err))
    }
    /// The same for functions that want to see errors.
    fn each(&self, args: &[Val], mut f: impl FnMut(&[Value]) -> Value) -> Val {
        self.arrayed.set(true);
        let grids: Vec<Grid> = match args.iter().map(|v| if v.many() { self.grid(v) } else { Ok(Grid::one(self.one(v).unwrap_or_else(Value::Err))) }).collect() { Ok(g) => g, Err(e) => return Val::One(Value::Err(e)) };
        let (h, w) = (grids.iter().map(|g| g.h).max().unwrap_or(1), grids.iter().map(|g| g.w).max().unwrap_or(1));
        if u64::from(h) * u64::from(w) > 4_000_000 { return Val::One(Value::Err(NumErr)); }
        let mut out = Vec::with_capacity((h * w) as usize);
        let mut v = vec![Value::Empty; args.len()];
        for r in 0..h { for c in 0..w {
            for (x, g) in v.iter_mut().zip(&grids) {
                let (i, j) = (if g.h == 1 { 0 } else { r }, if g.w == 1 { 0 } else { c });
                *x = if i < g.h && j < g.w { g.at(i, j).clone() } else { Value::Err(NA) };
            }
            out.push(f(&v));
        } }
        Val::Grid(Grid { h, w, v: out })
    }

    fn func(&self, name: &str, args: &[Expr]) -> Val {
        let Some(s) = spec(name) else {
            // A name that stands for a LAMBDA.
            let f = self.name(name);
            return if matches!(f, Val::Fn(_)) { self.apply(&f, args.iter().map(|a| self.ev(a)).collect()) } else { Val::One(Value::Err(Name)) };
        };
        let bad = Val::One(Value::Err(ErrorKind::Value));
        if args.len() < s.min || args.len() > s.max { return bad; }
        if s.kind == Kind::Lazy { return self.lazy(name, args); }
        let vals: Vec<Val> = args.iter().map(|a| self.ev(a)).collect();
        // Positions that take one value; given many, the function runs once for each.
        let lifted: Vec<usize> = (0..vals.len()).filter(|i| s.single(*i) && vals[*i].many()).collect();
        if lifted.is_empty() { return self.call(name, &vals).unwrap_or_else(|e| Val::One(Value::Err(e))); }
        let many: Vec<Val> = lifted.iter().map(|i| vals[*i].clone()).collect();
        let mut now = vals;
        self.each(&many, |v| {
            for (i, x) in lifted.iter().zip(v) { now[*i] = Val::One(x.clone()); }
            self.call(name, &now).and_then(|v| match &v { Val::Area(s, a) => self.at(*s, a.r0, a.c0), Val::Grid(g) => Ok(g.v[0].clone()), v => self.one(v) }).unwrap_or_else(Value::Err)
        })
    }

    /// Functions that must not calculate the arguments they do not use.
    fn lazy(&self, name: &str, args: &[Expr]) -> Val {
        let err = |e| Val::One(Value::Err(e));
        match name {
            "IF" => {
                let test = self.ev(&args[0]);
                if test.many() {
                    let v = [test, self.ev(&args[1]), args.get(2).map_or(Val::One(Value::Bool(false)), |e| self.ev(e))];
                    return self.each(&v, |v| match to_bool(&v[0]) { Ok(true) => v[1].clone(), Ok(false) => v[2].clone(), Err(e) => Value::Err(e) });
                }
                match self.bool(&test) { Ok(true) => self.ev(&args[1]), Ok(false) => args.get(2).map_or(Val::One(Value::Bool(false)), |e| self.ev(e)), Err(e) => err(e) }
            }
            "IFS" => {
                if args.len() % 2 != 0 { return err(ErrorKind::Value); }
                for p in args.chunks(2) { match self.bool(&self.ev(&p[0])) { Ok(true) => return self.ev(&p[1]), Ok(false) => {} Err(e) => return err(e) } }
                err(NA)
            }
            "IFERROR" | "IFNA" => {
                let hit = |v: &Value| if name == "IFNA" { *v == Value::Err(NA) } else { matches!(v, Value::Err(_)) };
                let v = self.ev(&args[0]);
                if v.many() { return self.each(&[v, self.ev(&args[1])], |v| if hit(&v[0]) { v[1].clone() } else { v[0].clone() }); }
                match self.one(&v) { Err(e) if hit(&Value::Err(e)) => self.ev(&args[1]), _ => v }
            }
            "SWITCH" => {
                let key = match self.one(&self.ev(&args[0])) { Ok(k) => k, Err(e) => return err(e) };
                let rest = &args[1..];
                for p in rest.chunks_exact(2) { match self.one(&self.ev(&p[0])) { Ok(v) if compare(&key, &v).is_eq() => return self.ev(&p[1]), Err(e) => return err(e), _ => {} } }
                if rest.len() % 2 == 1 { self.ev(&rest[rest.len() - 1]) } else { err(NA) }
            }
            "CHOOSE" => match self.num(&self.ev(&args[0])) {
                Ok(n) if n >= 1.0 && (n as usize) < args.len() => self.ev(&args[n as usize]),
                Ok(_) => err(ErrorKind::Value), Err(e) => err(e),
            },
            "LET" => {
                if args.len() % 2 == 0 { return err(ErrorKind::Value); }
                let start = self.scope.borrow().len();
                for p in args[..args.len() - 1].chunks_exact(2) {
                    let Expr::Name(n) = &p[0] else { self.scope.borrow_mut().truncate(start); return err(Name) };
                    let v = self.ev(&p[1]);
                    self.scope.borrow_mut().push((n.clone(), v));
                }
                let v = self.ev(&args[args.len() - 1]);
                self.scope.borrow_mut().truncate(start);
                v
            }
            "LAMBDA" | "MAP" | "REDUCE" | "SCAN" | "BYROW" | "BYCOL" | "MAKEARRAY" => self.lambdas(name, args).unwrap_or_else(err),
            "ISFORMULA" | "FORMULATEXT" => match self.ev(&args[0]) {
                Val::Area(s, a) => {
                    let f = Some(self.wb.input((s, a.r0, a.c0))).filter(|f| f.starts_with('='));
                    Val::One(if name == "ISFORMULA" { Value::Bool(f.is_some()) } else { f.map_or(Value::Err(NA), |f| Value::Text(f.into())) })
                }
                _ => err(ErrorKind::Value),
            },
            _ => err(Name),
        }
    }

    /// Finds `key` in one row or column; returns its position. `approx` expects ascending order.
    pub fn find(&self, key: &Value, line: &Val, approx: bool) -> R<u32> {
        let g;
        let mut found = None;
        let same = |v: &Value| std::mem::discriminant(v) == std::mem::discriminant(key);
        let mut test = |pos: u32, v: &Value| {
            if !same(v) { return; }
            if approx { if compare(v, key).is_le() { found = Some(pos); } }
            else if found.is_none() {
                let hit = match (key, v) { (Value::Text(p), Value::Text(t)) => wildcard(p, t), _ => compare(v, key).is_eq() };
                if hit { found = Some(pos); }
            }
        };
        match line {
            Val::Area(s, a) => {
                let special = matches!(key, Value::Text(t) if t.contains(['*', '?', '~']));
                if !approx && !special && (a.rows().max(a.cols()) > 64) {
                    if let Some(hit) = self.quick(key, *s, *a) { if hit.is_some() || !matches!(key, Value::Num(n) if n.fract() != 0.0) { return hit.ok_or(NA); } }
                }
                self.wb.for_each_in(*s, *a, |(r, c), v| test((r - a.r0) + (c - a.c0), v));
            }
            v => { g = self.grid(v)?; for (i, v) in g.v.iter().enumerate() { test(i as u32, v); } }
        }
        found.ok_or(NA)
    }
    /// Uses an index of the line once several formulas have searched it. None: not worth it yet.
    fn quick(&self, key: &Value, s: usize, a: Rect) -> Option<Option<u32>> {
        let k = (s, a.r0, a.c0, a.r1, a.c1);
        let mut lines = self.cache.lines.borrow_mut();
        let (uses, map) = lines.entry(k).or_default();
        *uses += 1;
        if *uses < 4 { return None; }
        let map = map.get_or_insert_with(|| {
            let mut m = Lines::new();
            self.wb.for_each_in(s, a, |(r, c), v| if let Some(l) = look(v) { m.entry(l).or_insert((r - a.r0) + (c - a.c0)); });
            Rc::new(m)
        });
        Some(look(key).and_then(|l| map.get(&l).copied()))
    }
}

fn binary(op: Op, a: &Value, b: &Value) -> R<Value> {
    match op {
        Op::Concat => Ok(Value::Text(to_text(a)? + &to_text(b)?)),
        Op::Add => finite(to_num(a)? + to_num(b)?),
        Op::Sub => finite(to_num(a)? - to_num(b)?),
        Op::Mul => finite(to_num(a)? * to_num(b)?),
        Op::Div => {
            let (x, y) = (to_num(a)?, to_num(b)?);
            if y == 0.0 { Err(Div0) } else { finite(x / y) }
        }
        Op::Pow => power(to_num(a)?, to_num(b)?),
        _ => Ok(Value::Bool(holds(op, compare(a, b)))),
    }
}
pub(crate) fn power(a: f64, b: f64) -> R<Value> {
    if a == 0.0 && b == 0.0 { return Err(NumErr); }
    if a == 0.0 && b < 0.0 { return Err(Div0); }
    finite(a.powf(b))
}
