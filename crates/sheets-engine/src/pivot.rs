//! PivotTables: what they are made of, how they are worked out, and the changes made to them.
//! Each keeps the data it was last refreshed with, as in Excel, so rearranging never reads the sheet again.
use crate::data::order;
use crate::formula::{self, Shift};
use crate::structure::Op;
use crate::value::{self, serial_to_date, Align, ErrorKind, Format, NumFmt, Value};
use crate::workbook::{Cell, Rect, Sheet, Workbook, MAX_COLS, MAX_ROWS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// Stands for the names of the values where a field could stand, as in the file.
pub(crate) const VALUES: i32 = -2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pivot {
    /// Unique in the workbook.
    pub name: String,
    /// The corner of the table itself; its filters stand above that.
    pub r: u32, pub c: u32,
    pub source: Data,
    /// In the order of the headings of the data, then the groups of dates.
    pub fields: Vec<Field>,
    pub rows: Vec<i32>, pub cols: Vec<i32>, pub filters: Vec<i32>,
    pub values: Vec<Measure>,
    pub form: Form,
    /// The column of totals at the right, and the row below.
    pub right_totals: bool, pub below_totals: bool,
    /// Excel's name, such as PivotStyleLight16.
    pub style: String,
    pub row_heads: bool, pub col_heads: bool, pub row_bands: bool, pub col_bands: bool,
    /// Why this one is only kept as it is.
    #[serde(skip_deserializing)] pub fixed: Option<String>,
    #[serde(skip)] pub(crate) cache: Arc<Cache>,
    #[serde(skip)] pub(crate) shape: Arc<Shape>,
    #[serde(skip)] pub(crate) file: File,
}
/// Where a PivotTable is in the file, and whether that is out of date.
#[derive(Clone, Debug, Default)]
pub(crate) struct File { pub part: Option<String>, pub touched: bool, pub broken: bool, pub attrs: Vec<(String, String)> }
/// A table or name, or else an area of a sheet. The area is also kept for a table, in case that goes.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Data { pub table: Option<String>, pub sheet: String, pub rect: Rect }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form { Compact, Outline, Tabular }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    pub name: String,
    /// text, number or date.
    pub kind: String,
    /// The field with the dates, when this groups them.
    pub base: Option<usize>, pub by: Option<By>,
    pub sort: Option<Sort>,
    /// An order of the user's own, by the keys of the items.
    pub order: Vec<String>,
    pub hidden: BTreeSet<String>,
    /// The one item chosen in a filter above the table.
    pub only: Option<String>,
    pub folded: BTreeSet<String>,
    pub no_subtotal: bool,
    #[serde(skip)] pub num: Format,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sort { pub down: bool, /** Which of the values decides; None goes by the items themselves. */ pub by: Option<usize> }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By { Days, Months, Quarters, Years }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measure { pub field: usize, pub how: How, pub name: String, #[serde(default)] pub show: Show, #[serde(default)] pub num: Format }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum How { Sum, Count, Average, Max, Min, Product, CountNums, StdDev, StdDevp, Var, Varp }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Show { #[default] Normal, PercentOfTotal, PercentOfCol, PercentOfRow }

/// The data as it was when the PivotTable was last refreshed.
#[derive(Debug, Default, PartialEq)]
pub struct Cache { pub fields: Vec<Column>, pub rows: usize, /** The file does not hold the rows. */ pub hollow: bool, pub part: Option<String>, pub touched: bool }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column { pub name: String, pub items: Vec<Value>, /** The item of each row. */ pub of: Vec<u32>, pub date: bool, pub num: Format, pub group: Option<Group> }
#[derive(Clone, Debug, PartialEq)]
pub struct Group { pub base: usize, pub by: By, pub from: f64, pub to: f64, /** The dates themselves, when a field groups its own. */ pub raw: Option<(Vec<Value>, Vec<u32>)> }

/// How the table lies on the sheet, counted from its corner.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shape {
    /// Rows above the corner, for the filters.
    pub above: u32,
    pub rows: u32, pub cols: u32,
    /// Rows of headings and columns of labels.
    pub heads: u32, pub labels: u32,
    /// What each row below the headings is: 0 plain, 1 the head of a group, 2 a subtotal, 3 the total. Then the same for columns.
    pub row_kinds: Vec<u8>, pub col_kinds: Vec<u8>,
    /// The innermost field of each, or -1, the key of its item, and the number of the value.
    pub row_lines: Vec<(i32, String, usize)>, pub col_lines: Vec<(i32, String, usize)>,
    pub folds: Vec<Fold>, pub buttons: Vec<Button>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fold { pub r: u32, pub c: u32, pub field: usize, pub key: String, pub shut: bool }
/// Opens a menu to choose items. `field` is None where one button serves all fields of the area. Rows count from the first filter.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Button { pub r: u32, pub c: u32, pub area: &'static str, pub field: Option<usize> }
#[derive(Clone, Debug, Serialize)]
pub struct PivotView { #[serde(flatten)] pub pivot: Pivot, pub area: Rect, pub shape: Shape }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry { pub key: String, pub text: String, pub on: bool }

pub(crate) struct Choice { pub item: u32, pub key: String, pub on: bool, /** Some row has it. */ pub used: bool, /** Some row that the other filters let through has it. */ pub data: bool }

impl How {
    pub fn word(self) -> &'static str { match self { How::Sum => "Sum", How::Count | How::CountNums => "Count", How::Average => "Average", How::Max => "Max", How::Min => "Min", How::Product => "Product", How::StdDev => "StdDev", How::StdDevp => "StdDevp", How::Var => "Var", How::Varp => "Varp" } }
}

pub(crate) fn key(v: &Value) -> String {
    match v { Value::Empty => String::new(), Value::Num(n) => format!("n{}", value::full_number(*n)), Value::Text(t) => format!("t{}", t.to_lowercase()), Value::Bool(b) => format!("b{b}"), Value::Err(e) => format!("e{}", e.as_str()) }
}
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/// Names of days and months go in their own order, as in Excel.
fn place_in_list(items: &[Value]) -> Option<Vec<usize>> {
    const LISTS: [&[&str]; 4] = [&MONTHS, &["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"], &["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"], &["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]];
    LISTS.iter().find_map(|l| items.iter().map(|v| match v { Value::Text(t) => l.iter().position(|x| x.eq_ignore_ascii_case(t)), Value::Empty => Some(99), _ => None }).collect())
}

impl Group {
    fn us(n: f64) -> String { serial_to_date(n).map(|(y, m, d)| format!("{m}/{d}/{y}")).unwrap_or_default() }
    /// The names of the groups, with one before the first date and one after the last.
    pub fn texts(&self) -> Vec<String> {
        let year = |n: f64| serial_to_date(n).map_or(1900, |d| d.0);
        let mut l = vec![format!("<{}", Group::us(self.from))];
        match self.by {
            By::Days => { for (m, n) in [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() { for d in 1..=n { l.push(format!("{d}-{}", MONTHS[m])); } } }
            By::Months => l.extend(MONTHS.map(String::from)),
            By::Quarters => l.extend((1..=4).map(|q| format!("Qtr{q}"))),
            By::Years => l.extend((year(self.from)..=year(self.to.max(self.from + 1.0) - 1e-9)).map(|y| y.to_string())),
        }
        l.push(format!(">{}", Group::us(self.to)));
        l
    }
    pub fn place(&self, v: &Value, count: usize) -> u32 {
        let Value::Num(n) = v else { return 0 };
        if *n < self.from { return 0; }
        let Some((y, m, d)) = serial_to_date(*n).filter(|_| *n < self.to) else { return count as u32 - 1 };
        (match self.by {
            By::Days => [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335][m as usize - 1] + d,
            By::Months => m, By::Quarters => (m + 2) / 3,
            By::Years => y - serial_to_date(self.from).map_or(1900, |d| d.0) + 1,
        }) as u32
    }
}

impl Cache {
    /// Groups the dates of a field. Its own dates stay beside the groups when `own` is set.
    pub(crate) fn group(&self, base: usize, by: By, name: String, own: bool) -> Option<Column> {
        let c = &self.fields[base];
        let (items, of) = match &c.group { Some(g) => g.raw.as_ref().map(|r| (&r.0, &r.1))?, None => (&c.items, &c.of) };
        let nums = items.iter().filter_map(|v| if let Value::Num(n) = v { Some(*n) } else { None });
        let (from, to) = nums.fold((f64::INFINITY, 0f64), |a, n| (a.0.min(n), a.1.max(n)));
        if !from.is_finite() { return None; }
        let g = Group { base, by, from: from.floor(), to: to.floor() + 1.0, raw: own.then(|| (items.clone(), of.clone())) };
        let texts = g.texts();
        let place: Vec<u32> = items.iter().map(|v| g.place(v, texts.len())).collect();
        Some(Column { name, of: of.iter().map(|i| place[*i as usize]).collect(), items: texts.into_iter().map(Value::Text).collect(), date: false, num: Format::default(), group: Some(g) })
    }
    /// What a row of the data holds in a field.
    pub(crate) fn raw(&self, f: usize, row: usize) -> &Value {
        let c = &self.fields[f];
        match c.group.as_ref().and_then(|g| g.raw.as_ref()) { Some((items, of)) => &items[of[row] as usize], None => &c.items[c.of[row] as usize] }
    }
}

// ---- Working it out ----

#[derive(Clone)]
struct Acc { all: u32, n: u32, sum: f64, squares: f64, product: f64, lo: f64, hi: f64, error: Option<ErrorKind> }
impl Acc {
    const NEW: Acc = Acc { all: 0, n: 0, sum: 0.0, squares: 0.0, product: 1.0, lo: f64::INFINITY, hi: f64::NEG_INFINITY, error: None };
    fn add(&mut self, v: &Value) {
        if *v != Value::Empty { self.all += 1; }
        match v {
            Value::Num(x) => { self.n += 1; self.sum += x; self.squares += x * x; self.product *= x; self.lo = self.lo.min(*x); self.hi = self.hi.max(*x); }
            Value::Err(e) => { self.error.get_or_insert(*e); }
            _ => {}
        }
    }
    fn result(&self, how: How) -> Value {
        match how { How::Count => return Value::Num(self.all.into()), How::CountNums => return Value::Num(self.n.into()), _ => {} }
        if let Some(e) = self.error { return Value::Err(e); }
        let n = f64::from(self.n);
        let spread = |less: f64| if n <= less { Value::Err(ErrorKind::Div0) } else { Value::Num((self.squares - self.sum * self.sum / n).max(0.0) / (n - less)) };
        let root = |v: Value| if let Value::Num(x) = v { Value::Num(x.sqrt()) } else { v };
        match how {
            How::Average => if self.n == 0 { Value::Err(ErrorKind::Div0) } else { Value::Num(self.sum / n) },
            How::Var => spread(1.0), How::Varp => spread(0.0), How::StdDev => root(spread(1.0)), How::StdDevp => root(spread(0.0)),
            _ if self.n == 0 => Value::Num(0.0),
            How::Max => Value::Num(self.hi), How::Min => Value::Num(self.lo), How::Product => Value::Num(self.product),
            _ => Value::Num(self.sum),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind { Item, /** The name of a group above its items; with its total if so. */ Head(bool), Sub, Grand, /** No fields at all. */ Only }
/// A row or column of the finished table.
#[derive(Clone, Debug)]
pub(crate) struct Line { pub kind: Kind, node: u32, /** The item of each field; the number of a value where those stand, -1 for a level left out. */ pub keys: Vec<i64>, /** How many of them are the same as before. */ pub from: usize, pub val: usize }
#[derive(Default)]
struct Node { item: u32, kids: Vec<u32> }
struct Axis<'a> { p: &'a Pivot, dims: &'a [i32], nodes: Vec<Node>, folded: Vec<HashSet<u32>>, outline: bool }
pub(crate) struct Grid { pub rows: Vec<Line>, pub cols: Vec<Line>, sums: HashMap<(u32, u32), Vec<Acc>> }

impl Axis<'_> {
    fn values_in(&self, d: usize) -> bool { self.dims[d..].contains(&VALUES) }
    fn is_last(&self, d: usize) -> bool { self.dims[d + 1..].iter().all(|x| *x == VALUES) }
    fn walk(&self, d: usize, node: u32, val: usize, shut: bool, keys: &mut Vec<i64>, out: &mut Vec<Line>) {
        let Some(&dim) = self.dims.get(d) else { out.push(Line { kind: Kind::Item, node, keys: keys.clone(), from: 0, val }); return };
        if dim == VALUES {
            for i in 0..self.p.values.len() { keys.push(i as i64); if shut { self.walk(self.dims.len(), node, i, shut, keys, out); } else { self.walk(d + 1, node, i, shut, keys, out); } keys.pop(); }
            return;
        }
        let (last, inner, f) = (self.is_last(d), self.values_in(d), dim as usize);
        let subtotal = !self.p.fields[f].no_subtotal;
        for &k in &self.nodes[node as usize].kids {
            let item = self.nodes[k as usize].item;
            let shut = !last && self.folded[d].contains(&item);
            keys.push(item.into());
            let line = |kind: Kind, val: usize, keys: &Vec<i64>| Line { kind, node: k, keys: keys.clone(), from: 0, val };
            let head = self.outline && (inner || !last && !shut);
            if head { out.push(line(Kind::Head(subtotal && !inner), val, keys)); }
            if shut && !inner { if !head { out.push(line(Kind::Item, val, keys)); } }
            else if shut {
                let at = (d + 1..).find(|i| self.dims[*i] == VALUES).unwrap();
                let was = keys.len();
                keys.resize(at, -1);
                self.walk(at, k, val, true, keys, out);
                keys.truncate(was);
            } else { self.walk(d + 1, k, val, false, keys, out); }
            if subtotal && !last && !shut && (!self.outline || inner) {
                if inner { for i in 0..self.p.values.len() { out.push(line(Kind::Sub, i, keys)); } } else { out.push(line(Kind::Sub, val, keys)); }
            }
            keys.pop();
        }
    }
    fn lines(&self, grand: bool) -> Vec<Line> {
        if self.dims.is_empty() { return vec![Line { kind: Kind::Only, node: 0, keys: vec![], from: 0, val: 0 }]; }
        let mut out = Vec::new();
        self.walk(0, 0, 0, false, &mut vec![], &mut out);
        if grand && self.dims.iter().any(|d| *d != VALUES) {
            for val in 0..if self.values_in(0) { self.p.values.len() } else { 1 } { out.push(Line { kind: Kind::Grand, node: 0, keys: vec![0], from: 0, val }); }
        }
        let mut shown: Vec<i64> = Vec::new();
        for l in &mut out {
            match l.kind {
                Kind::Item | Kind::Head(_) => { l.from = l.keys.iter().zip(&shown).take_while(|(a, b)| a == b).count(); shown.clone_from(&l.keys); }
                Kind::Sub => l.from = l.keys.len() - 1,
                _ => {}
            }
        }
        out
    }
}

impl Pivot {
    pub(crate) fn area(&self) -> Rect {
        let s = &self.shape;
        Rect { r0: self.r - s.above.min(self.r), c0: self.c, r1: self.r + s.rows.max(1) - 1, c1: self.c + s.cols.max(if s.above > 0 { 2 } else { 1 }) - 1 }
    }
    fn placed(&self) -> impl Iterator<Item = i32> { self.rows.iter().chain(&self.cols).chain(&self.filters).copied() }
    pub(crate) fn caption(&self, f: usize, item: i64) -> String {
        match &self.cache.fields[f].items[item as usize] { Value::Empty => "(blank)".into(), v => value::display(v, &self.fields[f].num) }
    }
    /// The items of a field in the order they are shown.
    pub(crate) fn sorted(&self, f: usize) -> Vec<u32> {
        let x = &self.fields[f];
        let mut l = self.sorted_by(f, !x.sort.is_some_and(|s| s.down && s.by.is_none()));
        if x.sort.is_none() && !x.order.is_empty() {
            let at: HashMap<&str, usize> = x.order.iter().enumerate().map(|(i, k)| (k.as_str(), i)).collect();
            l.sort_by_key(|i| at.get(key(&self.cache.fields[f].items[*i as usize]).as_str()).copied().unwrap_or(usize::MAX));
        }
        l
    }
    fn sorted_by(&self, f: usize, up: bool) -> Vec<u32> {
        let c = &self.cache.fields[f];
        let mut l: Vec<u32> = (0..c.items.len() as u32).collect();
        if c.group.is_some() { if !up { l.reverse(); } }
        else if let Some(at) = place_in_list(&c.items) { l.sort_by_key(|i| { let p = at[*i as usize]; if up || p == 99 { p } else { 50 - p } }); }
        else { l.sort_by(|a, b| order(&c.items[*a as usize], &c.items[*b as usize], up)); }
        l
    }
    /// The items of a field for a slicer.
    pub(crate) fn slice_items(&self, f: usize, down: bool) -> Vec<Choice> {
        let (c, x) = (&self.cache.fields[f], &self.fields[f]);
        let (mut used, mut data) = (vec![false; c.items.len()], vec![false; c.items.len()]);
        for i in &c.of { used[*i as usize] = true; }
        for r in self.passing(Some(f)) { data[c.of[r] as usize] = true; }
        self.sorted_by(f, !down).into_iter().map(|i| { let k = key(&c.items[i as usize]); Choice { item: i, on: x.only.as_ref().map_or(!x.hidden.contains(&k), |o| *o == k), key: k, used: used[i as usize], data: data[i as usize] } }).collect()
    }
    /// Works out how a table from the file lies. False when it is not what the file shows.
    pub(crate) fn settle(&mut self, at: Rect) -> bool {
        let Ok(l) = self.lay() else { return false };
        self.shape = Arc::new(l.shape);
        (self.shape.rows, self.shape.cols) == (at.rows(), at.cols()) && self.shape.above <= self.r
    }
    /// Takes the size of a table from the file.
    pub(crate) fn assume(&mut self, at: Rect) { self.shape = Arc::new(Shape { above: if self.filters.is_empty() { 0 } else { self.filters.len() as u32 + 1 }, rows: at.rows(), cols: at.cols(), ..Shape::default() }); }
    /// Which rows of the data the filters let through, leaving one field out if asked.
    fn passing(&self, but: Option<usize>) -> Vec<usize> {
        let tests: Vec<(&[u32], Vec<bool>)> = self.fields.iter().enumerate().filter(|(f, x)| Some(*f) != but && (x.only.is_some() || !x.hidden.is_empty()))
            .map(|(f, x)| { let c = &self.cache.fields[f]; (c.of.as_slice(), c.items.iter().map(|v| { let k = key(v); x.only.as_ref().map_or(!x.hidden.contains(&k), |o| *o == k) }).collect()) }).collect();
        (0..self.cache.rows).filter(|r| tests.iter().all(|(of, on)| on[of[*r] as usize])).collect()
    }
    fn axis<'a>(&'a self, dims: &'a [i32], outline: bool) -> Axis<'a> {
        let folded = dims.iter().map(|d| if *d == VALUES || self.fields[*d as usize].folded.is_empty() { HashSet::new() } else { let x = &self.fields[*d as usize].folded; self.cache.fields[*d as usize].items.iter().enumerate().filter(|(_, v)| x.contains(&key(v))).map(|(i, _)| i as u32).collect() }).collect();
        Axis { p: self, dims, nodes: vec![Node::default()], folded, outline }
    }
    pub(crate) fn grid(&self) -> Grid { self.work(&mut |_, _, _| {}) }
    /// `each` hears of every row of the data with its places among the rows and columns.
    fn work(&self, each: &mut dyn FnMut(usize, &[u32], &[u32])) -> Grid {
        let mut axes = [self.axis(&self.rows, self.form != Form::Tabular), self.axis(&self.cols, false)];
        let mut ids: [HashMap<(u32, u32), u32>; 2] = Default::default();
        let mut paths = [vec![0u32], vec![0u32]];
        let mut sums: HashMap<(u32, u32), Vec<Acc>> = HashMap::new();
        for row in self.passing(None) {
            for a in 0..2 {
                let x = &mut axes[a];
                paths[a].truncate(1);
                let mut at = 0;
                for d in x.dims.iter().filter(|d| **d != VALUES) {
                    let item = self.cache.fields[*d as usize].of[row];
                    let nodes = &mut x.nodes;
                    at = *ids[a].entry((at, item)).or_insert_with(|| { let n = nodes.len() as u32; nodes.push(Node { item, kids: vec![] }); nodes[at as usize].kids.push(n); n });
                    paths[a].push(at);
                }
            }
            each(row, &paths[0], &paths[1]);
            for a in &paths[0] { for b in &paths[1] {
                let l = sums.entry((*a, *b)).or_insert_with(|| vec![Acc::NEW; self.values.len()]);
                for (m, x) in self.values.iter().zip(l) { x.add(self.cache.raw(m.field, row)); }
            } }
        }
        for (a, x) in axes.iter_mut().enumerate() {
            let mut level = vec![0u32];
            for d in x.dims.iter().filter(|d| **d != VALUES) {
                let f = *d as usize;
                let mut rank = vec![0; self.cache.fields[f].items.len()];
                for (i, k) in self.sorted(f).into_iter().enumerate() { rank[k as usize] = i; }
                let by = self.fields[f].sort.and_then(|s| Some((s.by.filter(|b| *b < self.values.len())?, s.down)));
                let mut next = Vec::new();
                for n in level {
                    let mut kids = std::mem::take(&mut x.nodes[n as usize].kids);
                    kids.sort_by_key(|k| rank[x.nodes[*k as usize].item as usize]);
                    if let Some((m, down)) = by {
                        let of = |k: u32| sums.get(&if a == 0 { (k, 0) } else { (0, k) }).map_or(Value::Empty, |l| l[m].result(self.values[m].how));
                        kids.sort_by(|p, q| order(&of(*p), &of(*q), !down));
                    }
                    next.extend(&kids);
                    x.nodes[n as usize].kids = kids;
                }
                level = next;
            }
        }
        Grid { rows: axes[0].lines(self.below_totals), cols: axes[1].lines(self.right_totals), sums }
    }
    /// Which value a crossing shows.
    fn measure(&self, row: &Line, col: &Line) -> Option<usize> { (!self.values.is_empty()).then(|| if self.rows.contains(&VALUES) { row.val } else if self.cols.contains(&VALUES) { col.val } else { 0 }) }
    fn result(&self, g: &Grid, row: &Line, col: &Line) -> Value {
        let Some(m) = self.measure(row, col).filter(|_| row.kind != Kind::Head(false)) else { return Value::Empty };
        let x = &self.values[m];
        let at = |a: u32, b: u32| g.sums.get(&(a, b)).map(|l| l[m].result(x.how));
        let v = at(row.node, col.node);
        let whole = match x.show { Show::Normal => return v.unwrap_or(Value::Empty), Show::PercentOfTotal => at(0, 0), Show::PercentOfRow => at(row.node, 0), Show::PercentOfCol => at(0, col.node) };
        match (v, whole) {
            (Some(Value::Err(e)), _) | (_, Some(Value::Err(e))) => Value::Err(e),
            (v, Some(Value::Num(w))) => if w == 0.0 { Value::Err(ErrorKind::Div0) } else { Value::Num(v.map_or(0.0, |v| if let Value::Num(n) = v { n } else { 0.0 }) / w) },
            _ => Value::Empty,
        }
    }
    fn attr(&self, k: &str) -> Option<&str> { self.file.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str()) }
    /// The number format a value is shown with.
    pub(crate) fn shown_as(&self, m: &Measure) -> Format { if m.show != Show::Normal && m.num == Format::default() { Format { num: NumFmt::Percent, decimals: Some(2), ..Format::default() } } else { m.num.clone() } }
}

/// The finished cells, counted from the first filter, and what each row and column is about.
struct Laid { shape: Shape, cells: Vec<(u32, u32, Value, Format)>, rows: Vec<String>, cols: Vec<String> }
const LEFT: Format = Format { bold: false, italic: false, underline: false, strike: false, double: false, script: 0, rotate: 0, shrink: false, unlocked: false, veiled: false, wrap: false, align: Some(Align::Left), valign: None, indent: 0, num: NumFmt::General, decimals: None, color: None, fill: None, font: None, size: None, symbol: None, code: None, borders: 0, lines: None };

impl Pivot {
    fn lay(&self) -> Result<Laid, String> {
        let above = if self.filters.is_empty() { 0 } else { self.filters.len() as u32 + 1 };
        let (mut cells, mut row_ids, mut buttons) = (Vec::new(), Vec::new(), Vec::new());
        let text = |t: &str| Value::Text(t.into());
        for (i, f) in self.filters.iter().enumerate() {
            let (i, f) = (i as u32, *f as usize);
            let x = &self.fields[f];
            let now = match &x.only { Some(k) => self.cache.fields[f].items.iter().position(|v| key(v) == *k).map_or("(All)".into(), |n| self.caption(f, n as i64)), None if !x.hidden.is_empty() => "(Multiple Items)".into(), None => "(All)".into() };
            cells.push((i, 0, text(&x.name), LEFT.plain()));
            cells.push((i, 1, text(&now), LEFT.plain()));
            buttons.push(Button { r: i, c: 1, area: "filters", field: Some(f) });
            row_ids.push(format!("f{}", x.name));
        }
        if above > 0 { row_ids.push(String::new()); }
        if self.rows.is_empty() && self.cols.is_empty() && self.values.is_empty() {
            let (rows, cols) = if above > 0 { (1, 1) } else { (18, 3) };
            row_ids.extend((0..rows).map(|i| format!("e{i}")));
            return Ok(Laid { shape: Shape { above, rows, cols, heads: 0, buttons, ..Shape::default() }, cells, rows: row_ids, cols: (0..cols).map(|i| format!("l{i}")).collect() });
        }
        let mut g = self.grid();
        if self.rows.is_empty() && self.values.is_empty() { g.rows.clear(); }
        let compact = self.form == Form::Compact;
        let one = self.values.len() == 1;
        let labels = if self.rows.is_empty() { u32::from(one && !self.cols.is_empty()) } else if compact { 1 } else { self.rows.len() as u32 };
        let flat = self.cols.is_empty() || self.cols == [VALUES];
        let heads = if flat { 1 } else { 1 + self.cols.len() as u32 };
        let data = if self.cols.is_empty() && self.values.is_empty() { 0 } else { g.cols.len() as u32 };
        let (rows, cols) = (heads + g.rows.len() as u32, labels + data);
        if self.r + rows > MAX_ROWS || self.c + cols > MAX_COLS { return Err("The PivotTable does not fit on the sheet. Take out a field with many different values.".into()); }
        let name = |d: i32| if d == VALUES { "Values".to_string() } else { self.fields[d as usize].name.clone() };
        let id = |l: &Line, dims: &[i32]| format!("{:?}{}|{}", l.kind, if dims.contains(&VALUES) { l.val } else { 0 }, if matches!(l.kind, Kind::Grand) { String::new() } else { l.keys.iter().zip(dims).map(|(k, d)| if *d == VALUES || *k < 0 { k.to_string() } else { key(&self.cache.fields[*d as usize].items[*k as usize]) }).collect::<Vec<_>>().join("\u{1}") });
        // What stands at a level of a line.
        let label = |k: i64, d: i32| -> (Value, Format) {
            if d == VALUES { return (text(&self.values[k as usize].name), LEFT); }
            let (c, x) = (&self.cache.fields[d as usize], &self.fields[d as usize]);
            match &c.items[k as usize] { Value::Empty => (text("(blank)"), LEFT), v @ Value::Num(_) => (v.clone(), Format { num: x.num.num, decimals: x.num.decimals, symbol: x.num.symbol.clone(), code: x.num.code.clone(), ..LEFT }), v => (v.clone(), LEFT) }
        };
        let total = |l: &Line, dims: &[i32]| match l.kind {
            Kind::Sub => { let d = l.keys.len() - 1; let what = self.caption(dims[d] as usize, l.keys[d]); if dims[d..].contains(&VALUES) { format!("{what} {}", self.values[l.val].name) } else { format!("{what} Total") } }
            _ if dims.contains(&VALUES) => format!("Total {}", self.values[l.val].name),
            _ => self.attr("grandTotalCaption").unwrap_or("Grand Total").to_string(),
        };
        let mut folds = Vec::new();
        let fold = |l: &Line, dims: &[i32], k: usize, r: u32, c: u32, folds: &mut Vec<Fold>| {
            if dims[k] == VALUES || l.keys[k] < 0 || dims[k + 1..].iter().all(|d| *d == VALUES) { return; }
            let f = dims[k] as usize;
            let key = key(&self.cache.fields[f].items[l.keys[k] as usize]);
            folds.push(Fold { r, c, field: f, shut: self.fields[f].folded.contains(&key), key });
        };
        // Headings.
        if !flat {
            if one && !self.rows.is_empty() { cells.push((above, 0, text(&self.values[0].name), LEFT.plain())); }
            if compact { cells.push((above, labels, text(self.attr("colHeaderCaption").unwrap_or("Column Labels")), LEFT.plain())); buttons.push(Button { r: above, c: labels, area: "cols", field: None }); }
            else { for (j, d) in self.cols.iter().enumerate().filter(|(j, _)| (*j as u32) < data) { cells.push((above, labels + j as u32, text(&name(*d)), LEFT.plain())); if *d != VALUES { buttons.push(Button { r: above, c: labels + j as u32, area: "cols", field: Some(*d as usize) }); } } }
            for (j, l) in g.cols.iter().enumerate() {
                let c = labels + j as u32;
                match l.kind {
                    Kind::Item => for k in l.from..l.keys.len() { if l.keys[k] >= 0 { let (v, f) = label(l.keys[k], self.cols[k]); cells.push((above + 1 + k as u32, c, v, f)); fold(l, &self.cols, k, 1 + k as u32, c, &mut folds); } },
                    Kind::Sub => cells.push((above + l.keys.len() as u32, c, text(&total(l, &self.cols)), LEFT)),
                    _ => cells.push((above + 1, c, text(&total(l, &self.cols)), LEFT)),
                }
            }
        } else if self.cols == [VALUES] { for (j, m) in self.values.iter().enumerate() { cells.push((above, labels + j as u32, text(&m.name), LEFT.plain())); } }
        else if one && !self.rows.contains(&VALUES) { cells.push((above, labels, text(&self.values[0].name), LEFT.plain())); }
        let last = above + heads - 1;
        if !self.rows.is_empty() {
            if compact { let t = if self.rows == [VALUES] { "Values" } else { self.attr("rowHeaderCaption").unwrap_or("Row Labels") }; cells.push((last, 0, text(t), LEFT.plain())); if self.rows != [VALUES] { buttons.push(Button { r: last, c: 0, area: "rows", field: None }); } }
            else { for (j, d) in self.rows.iter().enumerate() { cells.push((last, j as u32, text(&name(*d)), LEFT.plain())); if *d != VALUES { buttons.push(Button { r: last, c: j as u32, area: "rows", field: Some(*d as usize) }); } } }
        }
        row_ids.extend((0..heads).map(|i| format!("h{i}")));
        // The rows themselves.
        let looks: Vec<Format> = self.values.iter().map(|m| self.shown_as(m)).collect();
        for (i, l) in g.rows.iter().enumerate() {
            let r = above + heads + i as u32;
            match l.kind {
                Kind::Item | Kind::Head(_) if compact => { let k = l.keys.len() - 1; let (v, f) = label(l.keys[k], self.rows[k]); cells.push((r, 0, v, Format { indent: (l.keys.iter().filter(|k| **k >= 0).count() - 1).min(15) as u8, ..f })); fold(l, &self.rows, k, r - above, 0, &mut folds); }
                Kind::Item | Kind::Head(_) => for k in l.from..l.keys.len() { if l.keys[k] >= 0 { let (v, f) = label(l.keys[k], self.rows[k]); cells.push((r, k as u32, v, f)); fold(l, &self.rows, k, r - above, k as u32, &mut folds); } },
                Kind::Sub => { let d = l.keys.len() as u32 - 1; let at = if compact { 0 } else { d }; cells.push((r, at, text(&total(l, &self.rows)), Format { indent: if compact { d.min(15) as u8 } else { 0 }, ..LEFT })); }
                Kind::Grand => cells.push((r, 0, text(&total(l, &self.rows)), LEFT)),
                Kind::Only => if labels > 0 { cells.push((r, 0, text(&self.values[0].name), LEFT)); },
            }
            for (j, c) in g.cols.iter().enumerate().take(data as usize) {
                let v = self.result(&g, l, c);
                if v != Value::Empty { cells.push((r, labels + j as u32, v, self.measure(l, c).map(|m| looks[m].clone()).unwrap_or_default())); }
            }
            row_ids.push(id(l, &self.rows));
        }
        let kind = |l: &Line, more: bool| match l.kind { Kind::Head(_) => 1, Kind::Item if more && l.keys.len() == 1 => 1, Kind::Sub => 2, Kind::Grand => 3, _ => 0 };
        let more = |dims: &[i32]| dims.iter().filter(|d| **d != VALUES).count() > 1;
        let line = |l: &Line, dims: &[i32]| { let x = l.keys.iter().zip(dims).rev().find(|x| *x.0 >= 0 && *x.1 != VALUES); (x.map_or(-1, |x| *x.1), x.map_or(String::new(), |x| key(&self.cache.fields[*x.1 as usize].items[*x.0 as usize])), l.val) };
        // Only the one column of a compact table is set to the left.
        for x in &mut cells { if !(compact && x.1 == 0 && labels == 1 && x.0 >= above + heads) && x.1 < cols { x.3.align = None; } }
        let shape = Shape { above, rows, cols, heads, labels, row_kinds: g.rows.iter().map(|l| kind(l, more(&self.rows))).collect(), col_kinds: g.cols.iter().take(data as usize).map(|l| kind(l, false)).collect(), row_lines: g.rows.iter().map(|l| line(l, &self.rows)).collect(), col_lines: g.cols.iter().take(data as usize).map(|l| line(l, &self.cols)).collect(), folds, buttons };
        Ok(Laid { shape, cells, rows: row_ids, cols: (0..labels).map(|i| format!("l{i}")).chain(g.cols.iter().take(data as usize).map(|l| id(l, &self.cols))).collect() })
    }

    /// Puts the parts in order after a change: what is named must exist, and stand in one place.
    fn tidy(&mut self) -> Result<(), String> {
        let n = self.cache.fields.len() as i32;
        let mut seen = HashSet::new();
        if self.placed().any(|f| !(0..n).contains(&f) && f != VALUES || !seen.insert(f)) || self.filters.contains(&VALUES) || self.values.iter().any(|m| m.field >= n as usize) { return Err("Choose fields of this PivotTable.".into()); }
        let several = self.values.len() > 1;
        if !several { self.rows.retain(|f| *f != VALUES); self.cols.retain(|f| *f != VALUES); }
        else if !self.rows.contains(&VALUES) && !self.cols.contains(&VALUES) { self.cols.push(VALUES); }
        // Among the rows the values are always the innermost level.
        if let Some(i) = self.rows.iter().position(|f| *f == VALUES) { self.rows.remove(i); self.rows.push(VALUES); }
        for m in &mut self.values { m.name = m.name.trim_end_matches(['\n', '\r']).to_string(); }
        for (i, m) in self.values.iter().enumerate() {
            if m.name.trim().is_empty() || m.name.chars().count() > 255 { return Err("A value needs a name.".into()); }
            if self.values[..i].iter().any(|x| x.name.to_lowercase() == m.name.to_lowercase()) || self.fields.iter().any(|f| f.name.to_lowercase() == m.name.to_lowercase()) { return Err(format!("A field with the name \u{201c}{}\u{201d} already exists.", m.name)); }
        }
        let (filters, axes): (HashSet<i32>, HashSet<i32>) = (self.filters.iter().copied().collect(), self.rows.iter().chain(&self.cols).copied().collect());
        let count = self.values.len();
        for (i, x) in self.fields.iter_mut().enumerate() {
            let c = &self.cache.fields[i];
            if !filters.contains(&(i as i32)) { x.only = None; }
            if x.only.is_some() { x.hidden.clear(); }
            if x.sort.is_some_and(|s| s.by.is_some_and(|b| b >= count)) { x.sort = None; }
            if !axes.contains(&(i as i32)) { x.folded.clear(); }
            if x.hidden.is_empty() && x.only.is_none() { continue; }
            let keys: HashSet<String> = c.items.iter().map(key).collect();
            x.hidden.retain(|k| keys.contains(k));
            if x.only.as_ref().is_some_and(|k| !keys.contains(k)) { x.only = None; }
            if !keys.is_empty() && x.hidden.len() == keys.len() { return Err("Choose at least one item to show.".into()); }
        }
        Ok(())
    }
}
impl Format { fn plain(&self) -> Format { Format { align: None, ..self.clone() } } }

// ---- Changes ----

pub(crate) const IN_THE_WAY: &str = "Part of a PivotTable cannot be changed. Change its fields instead, or select all of it to delete it.";
const GONE: &str = "That PivotTable no longer exists.";

impl Workbook {
    pub(crate) fn pivot_views(&self, s: usize) -> Vec<PivotView> { self.sheets[s].pivots.iter().map(|p| PivotView { pivot: p.clone(), area: p.area(), shape: (*p.shape).clone() }).collect() }
    pub fn pivot_items(&self, s: usize, i: usize, field: usize) -> Vec<Entry> {
        let Some(p) = self.sheets.get(s).and_then(|x| x.pivots.get(i)).filter(|p| p.fixed.is_none() && field < p.fields.len()) else { return vec![] };
        let (x, c) = (&p.fields[field], &p.cache.fields[field]);
        let mut used = vec![false; c.items.len()];
        for i in &c.of { used[*i as usize] = true; }
        p.sorted(field).into_iter().filter(|i| used[*i as usize]).map(|i| { let k = key(&c.items[i as usize]); Entry { text: p.caption(field, i.into()), on: x.only.as_ref().map_or(!x.hidden.contains(&k), |o| *o == k), key: k } }).collect()
    }
    /// Whether typing or pasting here would break a PivotTable.
    pub(crate) fn guard_pivots(&self, edits: &[((usize, u32, u32), Option<Cell>)]) -> Result<(), String> {
        if self.sheets.iter().all(|s| s.pivots.is_empty()) { return Ok(()); }
        let hit = edits.iter().any(|((s, r, c), new)| self.sheets.get(*s).is_some_and(|x| x.pivots.iter().any(|p| p.area().contains(*r, *c))) && self.cell((*s, *r, *c)).map_or("", |x| x.input.as_str()) != new.as_ref().map_or("", |x| x.input.as_str()) && !(new.as_ref().is_some_and(|n| n.value == *self.value((*s, *r, *c)) && n.formula.is_none())));
        if hit { Err(IN_THE_WAY.into()) } else { Ok(()) }
    }
    /// The same after a larger change.
    pub(crate) fn check_pivots(&self, old: &[Arc<Sheet>], moved: bool) -> Result<(), String> {
        for (i, s) in self.sheets.iter().enumerate() {
            if s.pivots.iter().any(|p| p.file.broken) { return Err(IN_THE_WAY.into()); }
            let Some(o) = old.get(i).filter(|o| !moved && !o.pivots.is_empty() && !Arc::ptr_eq(o, s)) else { continue };
            for p in &o.pivots {
                if !s.pivots.iter().any(|q| q.name == p.name && (q.r, q.c) == (p.r, p.c) && Arc::ptr_eq(&q.shape, &p.shape)) { continue; }
                let words = |x: &Sheet| { let mut l = Vec::new(); x.each(p.area(), &mut |r, c, x| if x.value != Value::Empty { l.push((r, c, key(&x.value))); }); l };
                if words(o) != words(s) { return Err(IN_THE_WAY.into()); }
            }
        }
        Ok(())
    }
    /// Moves PivotTables and the areas they are made from with their cells.
    pub(crate) fn follow_pivots(&mut self, s: usize, sh: &Shift) {
        let name = self.sheets[s].name.clone();
        for i in 0..self.sheets.len() {
            if !self.sheets[i].pivots.iter().any(|p| i == s || p.source.sheet == name) { continue; }
            self.sheet_mut(i).pivots.retain_mut(|p| {
                if p.source.sheet == name { if let Some(a) = crate::structure::shift_rect(sh, p.source.rect) { p.source.rect = a; } }
                if i != s { return true; }
                let a = p.area();
                if !crate::structure::covered(sh, a) { return true; }
                let (from, to) = if sh.rows { (a.r0, a.r1) } else { (a.c0, a.c1) };
                let at = if sh.rows { &mut p.r } else { &mut p.c };
                if !sh.delete { if sh.at <= from { *at += sh.n; } else if sh.at <= to { p.file.broken = true; } return true; }
                let end = sh.at + sh.n;
                if sh.at <= from && end > to { return false; }
                if end <= from { *at -= sh.n; } else if sh.at <= to { p.file.broken = true; }
                true
            });
        }
    }
    pub(crate) fn rename_pivots(&mut self, was: &str, now: &str) {
        for i in 0..self.sheets.len() { if self.sheets[i].pivots.iter().any(|p| p.source.sheet == was) { for p in &mut self.sheet_mut(i).pivots { if p.source.sheet == was { p.source.sheet = now.into(); } } } }
    }
    /// `now` None leaves the area of a table that is a table no longer.
    pub(crate) fn rename_pivot_table(&mut self, was: &str, now: Option<&str>) {
        let area = self.sheets.iter().find_map(|s| s.lists.iter().find(|l| l.name == was).map(|l| (s.name.clone(), l.body())));
        for i in 0..self.sheets.len() { if self.sheets[i].pivots.iter().any(|p| p.source.table.as_deref() == Some(was)) { for p in &mut self.sheet_mut(i).pivots { if p.source.table.as_deref() == Some(was) {
            if now.is_none() && p.fixed.is_none() { p.file.touched = true; }
            p.source.table = now.map(String::from);
            if let (None, Some(a)) = (now, &area) { (p.source.sheet, p.source.rect) = a.clone(); }
        } } } }
    }
    /// The PivotTables of a copied sheet are new ones.
    pub(crate) fn copy_pivots(&mut self, s: usize) {
        for i in 0..self.sheets[s].pivots.len() {
            let name = self.pivot_name();
            let p = &mut self.sheet_mut(s).pivots[i];
            (p.name, p.file.part, p.file.touched) = (name, None, true);
        }
        self.sheet_mut(s).pivots.retain(|p| p.fixed.is_none());
    }
    fn pivot_name(&self) -> String { (1..).map(|i| format!("PivotTable{i}")).find(|n| !self.sheets.iter().flat_map(|s| &s.pivots).any(|p| p.name.eq_ignore_ascii_case(n))).unwrap() }

    /// Reads "Sales", "Sheet1!A1:F20" or a cell in a list as the data for a PivotTable.
    pub(crate) fn pivot_data(&self, s: usize, text: &str) -> Result<Data, String> {
        let bad = || "Choose a table or a list with headings in its first row.".to_string();
        let t = text.trim().trim_start_matches('=');
        if let Some((i, l)) = self.sheets.iter().enumerate().find_map(|(i, x)| x.lists.iter().find(|l| l.name.eq_ignore_ascii_case(t)).map(|l| (i, l))) { return Ok(Data { table: Some(l.name.clone()), sheet: self.sheets[i].name.clone(), rect: l.body() }); }
        if let Some(n) = self.names.iter().find(|n| n.name.eq_ignore_ascii_case(t)) { let (sheet, rect) = crate::xlsx::read_range(&n.refers).ok_or_else(bad)?; return Ok(Data { table: Some(n.name.clone()), sheet: sheet.ok_or_else(bad)?, rect }); }
        let (sheet, mut rect) = crate::xlsx::read_range(t).ok_or_else(bad)?;
        let i = match sheet { Some(n) => self.sheet_index(&n).ok_or_else(bad)?, None => s };
        if let Some(l) = self.list_at(i, rect.r0, rect.c0).map(|k| &self.sheets[i].lists[k]).filter(|l| l.rect == rect || rect == l.body() || (rect.rows(), rect.cols()) == (1, 1)) { return Ok(Data { table: Some(l.name.clone()), sheet: self.sheets[i].name.clone(), rect: l.body() }); }
        if (rect.rows(), rect.cols()) == (1, 1) { rect = self.region(i, rect.r0, rect.c0); }
        if let Some(u) = self.sheets[i].used() { (rect.r1, rect.c1) = (rect.r1.min(u.r1), rect.c1.min(u.c1)); }
        if rect.r1 <= rect.r0 || rect.c0 > rect.c1 { return Err(bad()); }
        Ok(Data { table: None, sheet: self.sheets[i].name.clone(), rect })
    }
    /// Reads the data as it is now.
    fn pivot_cache(&self, d: &mut Data) -> Result<Cache, String> {
        if let Some(t) = &d.table { *d = self.pivot_data(0, t).map_err(|_| "The data of this PivotTable is gone. Choose other data with Change data source.".to_string())?; }
        let s = self.sheet_index(&d.sheet).ok_or("The sheet with the data of this PivotTable is gone. Choose other data with Change data source.")?;
        let a = d.rect;
        let mut fields: Vec<Column> = Vec::new();
        for c in a.c0..=a.c1 {
            let head = self.display((s, a.r0, c));
            if head.trim().is_empty() { return Err(format!("Every column of the data needs a heading. {} is empty.", formula::cell_name(a.r0, c))); }
            let name = std::iter::once(head.clone()).chain((2..).map(|i| format!("{head}{i}"))).find(|n| !fields.iter().any(|f| f.name.eq_ignore_ascii_case(n))).unwrap();
            let mut x = Column { name, of: Vec::with_capacity(a.rows() as usize), ..Column::default() };
            let (mut ids, mut dates, mut nums): (HashMap<String, u32>, usize, usize) = (HashMap::new(), 0, 0);
            let mut num = None;
            for r in a.r0 + 1..=a.r1 {
                let cell = self.cell((s, r, c));
                let v = cell.map_or(Value::Empty, |x| if matches!(&x.value, Value::Text(t) if t.is_empty()) { Value::Empty } else { x.value.clone() });
                if let (Value::Num(_), Some(x)) = (&v, cell) { nums += 1; if x.fmt.is_date() { dates += 1; } num.get_or_insert_with(|| Format { num: x.fmt.num, decimals: x.fmt.decimals, symbol: x.fmt.symbol.clone(), code: x.fmt.code.clone(), ..Format::default() }); }
                let n = x.items.len() as u32;
                let i = *ids.entry(key(&v)).or_insert(n);
                if i == n { x.items.push(v); }
                x.of.push(i);
            }
            x.date = nums > 0 && dates == nums;
            x.num = num.unwrap_or_default();
            fields.push(x);
        }
        Ok(Cache { fields, rows: a.rows() as usize - 1, hollow: false, part: None, touched: true })
    }
    fn field_of(c: &Column) -> Field {
        let kind = if c.date { "date" } else if c.items.iter().any(|v| matches!(v, Value::Num(_))) && c.items.iter().all(|v| matches!(v, Value::Num(_) | Value::Empty | Value::Err(_))) { "number" } else { "text" };
        Field { name: c.name.clone(), kind: kind.into(), base: c.group.as_ref().map(|g| g.base), by: c.group.as_ref().map(|g| g.by), num: if c.date { c.num.clone() } else { Format::default() }, ..Field::default() }
    }

    /// Adds an empty PivotTable, on a new sheet before the one with the data unless a place is given.
    pub(crate) fn add_pivot(&mut self, s: usize, source: &str, to: Option<&str>) -> Result<(usize, Rect), String> {
        let mut source = self.pivot_data(s, source)?;
        let cache = self.pivot_cache(&mut source)?;
        if cache.rows == 0 { return Err("The list has headings but no rows.".into()); }
        // PivotTables of the same data share it, so that one slicer can filter them all.
        let shared = self.sheets.iter().flat_map(|s| &s.pivots).find(|p| p.source == source && p.cache.rows == cache.rows && p.cache.fields == cache.fields).map(|p| p.cache.clone());
        let cache = shared.unwrap_or_else(|| Arc::new(cache));
        let place = match to.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => { let (n, a) = crate::xlsx::read_range(t).ok_or("Choose a cell for the PivotTable.")?; Some((match n { Some(n) => self.sheet_index(&n).ok_or("That sheet does not exist.")?, None => s }, a.r0, a.c0)) }
            None => None,
        };
        let (name, mut fields) = (self.pivot_name(), Vec::new());
        for c in &cache.fields { fields.push(Workbook::field_of(c)); }
        let home = self.sheet_index(&source.sheet).unwrap_or(s);
        let new = Pivot { name, r: 2, c: 0, source, fields, rows: vec![], cols: vec![], filters: vec![], values: vec![], form: Form::Compact, right_totals: true, below_totals: true, style: "PivotStyleLight16".into(), row_heads: true, col_heads: true, row_bands: false, col_bands: false, fixed: None, cache, shape: Default::default(), file: File { touched: true, ..File::default() } };
        self.change((place.map_or(home, |p| p.0), 0, 0), |wb| {
            let (at, r, c) = match place { Some(p) => p, None => { wb.new_sheet_at(home, "Sheet"); (home, 2, 0) } };
            if wb.is_protected(at) { return Err("That sheet is protected. Unprotect it first.".into()); }
            wb.put_pivot(at, None, Pivot { r, c, ..new })?;
            Ok((at, wb.sheets[at].pivots.last().unwrap().area()))
        })
    }
    /// Inside a change: a new empty sheet at this place.
    pub(crate) fn new_sheet_at(&mut self, at: usize, stem: &str) {
        let name = (1..).map(|i| format!("{stem}{i}")).find(|n| self.sheet_index(n).is_none()).unwrap();
        let end = self.sheets.len();
        self.sheets.insert(at, Arc::new(Sheet::new(&name)));
        self.ops.push(Op::AddSheet(name));
        if end != at { self.ops.push(Op::Move(end, at)); }
    }

    /// Inside a change: lays a PivotTable out again, in place of the one that was there.
    fn put_pivot(&mut self, s: usize, i: Option<usize>, mut p: Pivot) -> Result<(), String> {
        p.tidy()?;
        p.file.touched = true;
        // The filters need room above the table.
        if !p.filters.is_empty() { p.r = p.r.max(p.filters.len() as u32 + 1); }
        let new = p.lay()?;
        let old = i.map(|i| self.sheets[s].pivots[i].clone());
        let was = old.as_ref().map(Pivot::area);
        p.shape = Arc::new(new.shape);
        let area = p.area();
        area.check()?;
        let x = &self.sheets[s];
        let meets = |a: Rect| a.r0 <= area.r1 && a.r1 >= area.r0 && a.c0 <= area.c1 && a.c1 >= area.c0;
        if x.pivots.iter().enumerate().any(|(k, q)| Some(k) != i && meets(q.area())) { return Err("A PivotTable cannot overlap another PivotTable. Move one of them first.".into()); }
        if x.lists.iter().any(|l| meets(l.rect)) { return Err("There is a table in the way. Choose another place for the PivotTable.".into()); }
        if x.merges.iter().any(|m| meets(*m)) { return Err("There are merged cells in the way. Choose another place for the PivotTable.".into()); }
        let mut hit = false;
        x.each(area, &mut |r, c, x| hit |= !x.input.is_empty() && !was.is_some_and(|a| a.contains(r, c)));
        if hit { return Err("The PivotTable needs more room, but there are other cells in the way. Move them first.".into()); }
        // Looks the user gave stay with the item they were given to.
        let mut looks: HashMap<(String, String), Format> = HashMap::new();
        if let (Some(o), Some(a)) = (&old, was) { if let Ok(l) = o.lay() {
            let set: HashMap<(u32, u32), &Format> = l.cells.iter().map(|x| ((x.0, x.1), &x.3)).collect();
            x.each(a, &mut |r, c, x| {
                let (i, j) = (r - a.r0, c - a.c0);
                let (Some(row), Some(col)) = (l.rows.get(i as usize), l.cols.get(j as usize)) else { return };
                let mut f = x.fmt.clone();
                let base = set.get(&(i, j)).map(|f| (*f).clone()).unwrap_or_default();
                let nums = |f: &Format| (f.num, f.decimals, f.symbol.clone(), f.code.clone());
                if nums(&f) == nums(&base) { (f.num, f.decimals, f.symbol, f.code) = Default::default(); }
                if (f.align, f.indent) == (base.align, base.indent) { (f.align, f.indent) = (None, 0); }
                if f != Format::default() { looks.insert((row.clone(), col.clone()), f); }
            });
        } }
        self.unlink_all();
        let cells = &mut self.sheet_mut(s).cells;
        if let Some(a) = was { cells.retain(|(c, r), _| !a.contains(*r, *c)); }
        cells.retain(|(c, r), x| !area.contains(*r, *c) || !x.input.is_empty());
        let mut wide: BTreeMap<u32, f64> = BTreeMap::new();
        let mut put = |r: u32, c: u32, v: Value, f: &Format| {
            let mut fmt = new.rows.get(r as usize).zip(new.cols.get(c as usize)).and_then(|(a, b)| looks.remove(&(a.clone(), b.clone()))).unwrap_or_default();
            if fmt.num == NumFmt::General && fmt.decimals.is_none() { (fmt.num, fmt.decimals, fmt.symbol, fmt.code) = (f.num, f.decimals, f.symbol.clone(), f.code.clone()); }
            if (fmt.align, fmt.indent) == (None, 0) { (fmt.align, fmt.indent) = (f.align, f.indent); }
            let chars = value::display(&v, &fmt).chars().count() as f64 * 7.3 + 16.0 + f64::from(fmt.indent) * 9.0;
            let w = wide.entry(area.c0 + c).or_default();
            *w = w.max(chars);
            let cell = Cell { input: value::literal_input(&v, &fmt), value: v, fmt, ..Cell::default() };
            if !cell.is_blank() { cells.insert((area.c0 + c, area.r0 + r), cell); }
        };
        for (r, c, v, f) in new.cells { put(r, c, v, &f); }
        for b in &p.shape.buttons { if let Some(w) = wide.get_mut(&(area.c0 + b.c)) { *w += 18.0; } }
        // Looks on cells that show nothing now.
        let index = |l: &[String]| l.iter().enumerate().map(|(i, k)| (k.clone(), i as u32)).collect::<HashMap<_, _>>();
        let (rows, cols) = (index(&new.rows), index(&new.cols));
        for ((a, b), fmt) in looks { if let (Some(r), Some(c)) = (rows.get(&a), cols.get(&b)) { let cell = Cell { fmt, ..Cell::default() }; if !cell.is_blank() { cells.entry((area.c0 + c, area.r0 + r)).or_insert(cell); } } }
        let empty = p.shape.row_kinds.is_empty();
        let x = self.sheet_mut(s);
        // As in Excel, columns fit what they show.
        if p.file.attrs.iter().find(|a| a.0 == "useAutoFormatting").is_none_or(|a| a.1 != "0") && !empty { for (c, w) in wide { x.widths.insert(c, w.clamp(40.0, 420.0).round()); } }
        match i { Some(i) => x.pivots[i] = p, None => x.pivots.push(p) }
        Ok(())
    }

    fn pivot(&self, s: usize, i: usize) -> Result<Pivot, String> {
        let p = self.sheets[s].pivots.get(i).ok_or(GONE)?;
        if let Some(why) = &p.fixed { return Err(format!("This PivotTable is kept as it is, because it uses {why}. Change it in Excel.")); }
        let mut p = p.clone();
        // Without its rows it has to read the data again first.
        if p.cache.hollow { p = self.fresh(p)?; }
        Ok(p)
    }
    /// The same PivotTable with the data as it is now.
    fn fresh(&self, mut p: Pivot) -> Result<Pivot, String> {
        let mut cache = self.pivot_cache(&mut p.source)?;
        cache.part.clone_from(&p.cache.part);
        let (cache, to) = Workbook::regroup(&p.cache, cache);
        Workbook::take_cache(&mut p, cache, &to);
        Ok(p)
    }
    /// Groups the dates in new data as in the old, and says where each field is now.
    fn regroup(old: &Cache, mut cache: Cache) -> (Arc<Cache>, Vec<Option<usize>>) {
        let find = |cache: &Cache, name: &str| cache.fields.iter().position(|c| c.name.eq_ignore_ascii_case(name));
        let mut to: Vec<Option<usize>> = Vec::new();
        for c in &old.fields {
            to.push(match &c.group {
                None => find(&cache, &c.name),
                // Dates are grouped again in the same way.
                Some(g) => {
                    let base = find(&cache, &old.fields[g.base].name);
                    let own = g.raw.is_some();
                    match base.and_then(|b| cache.group(b, g.by, c.name.clone(), own).map(|x| (b, x))) { Some((b, x)) if own => { cache.fields[b] = x; Some(b) } Some((_, x)) => { cache.fields.push(x); Some(cache.fields.len() - 1) } None => None }
                }
            });
        }
        (Arc::new(cache), to)
    }
    fn take_cache(p: &mut Pivot, cache: Arc<Cache>, to: &[Option<usize>]) {
        // Groups of dates stay in order when a new year comes in.
        for f in 0..p.fields.len() { if p.cache.fields[f].group.is_some() && p.sorted(f) == p.sorted_by(f, true) { p.fields[f].order.clear(); } }
        let mut fields: Vec<Field> = cache.fields.iter().map(Workbook::field_of).collect();
        for (i, n) in to.iter().enumerate() { if let Some(n) = n { let x = &p.fields[i]; let y = &mut fields[*n]; *y = Field { kind: y.kind.clone(), base: y.base, by: y.by, num: y.num.clone(), ..x.clone() }; } }
        let go = |l: &mut Vec<i32>| *l = l.iter().filter_map(|f| if *f == VALUES { Some(VALUES) } else { to[*f as usize].map(|n| n as i32) }).collect();
        for l in [&mut p.rows, &mut p.cols, &mut p.filters] { go(l); }
        p.values.retain_mut(|m| to[m.field].map(|n| m.field = n).is_some());
        (p.fields, p.cache) = (fields, cache);
    }

    /// Changes what `set` names. The interface sends whole lists of fields.
    pub(crate) fn set_pivot(&mut self, s: usize, i: usize, set: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
        let old = self.pivot(s, i)?;
        let bad = || "That setting is not valid.".to_string();
        let mut v = serde_json::to_value(&old).map_err(|_| bad())?;
        for (k, x) in set { if matches!(k.as_str(), "r" | "c" | "source" | "fields" | "fixed") { return Err(bad()); } *v.get_mut(k).ok_or_else(bad)? = x.clone(); }
        let mut new: Pivot = serde_json::from_value(v).map_err(|_| bad())?;
        for (a, b) in new.fields.iter_mut().zip(&old.fields) { a.num = b.num.clone(); }
        (new.cache, new.shape, new.file) = (old.cache.clone(), old.shape.clone(), old.file.clone());
        new.name = new.name.trim().to_string();
        if new.name.is_empty() || new.name.chars().count() > 255 { return Err("A PivotTable needs a name.".into()); }
        if new.name != old.name && self.sheets.iter().flat_map(|s| &s.pivots).any(|p| p.name.eq_ignore_ascii_case(&new.name) && p.name != old.name) { return Err("Another PivotTable has that name.".into()); }
        // A field that leaves the table shows everything again when it comes back.
        let kept: HashSet<i32> = new.placed().collect();
        let sliced = self.pivot_sliced(&old.name);
        for f in old.placed().filter(|f| *f != VALUES && !kept.contains(f)) { let x = &mut new.fields[f as usize]; x.only = None; if !sliced.contains(&old.cache.fields[f as usize].name) { x.hidden.clear(); } }
        self.change((s, old.r, old.c), |wb| {
            wb.put_pivot(s, Some(i), new.clone())?;
            if new.name != old.name { wb.rename_pivot_slicers(&old.name, &new.name); }
            Ok(())
        })
    }
    /// Changes how one field is shown: its order, subtotals and the items that are hidden or folded.
    pub(crate) fn set_pivot_field(&mut self, s: usize, i: usize, field: usize, set: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
        let mut p = self.pivot(s, i)?;
        let bad = || "That setting is not valid.".to_string();
        let old = p.fields.get(field).ok_or_else(bad)?.clone();
        let mut v = serde_json::to_value(&old).map_err(|_| bad())?;
        for (k, x) in set { if matches!(k.as_str(), "kind" | "base" | "by") { return Err(bad()); } *v.get_mut(k).ok_or_else(bad)? = x.clone(); }
        let mut new: Field = serde_json::from_value(v).map_err(|_| bad())?;
        new.num = old.num;
        if new.name.trim().is_empty() || p.fields.iter().enumerate().any(|(k, x)| k != field && x.name.eq_ignore_ascii_case(&new.name)) { return Err(format!("A field with the name \u{201c}{}\u{201d} already exists.", new.name)); }
        p.fields[field] = new;
        let what = p.cache.fields[field].name.clone();
        let follow = self.pivot_friends(&p.name, &what);
        let hidden = p.fields[field].hidden.clone();
        self.change((s, p.r, p.c), |wb| {
            wb.put_pivot(s, Some(i), p)?;
            // A slicer keeps the PivotTables it is connected to in step.
            for name in follow { if let Some((a, b)) = wb.pivot_place(&name) { if (a, b) != (s, i) { let mut q = wb.pivot(a, b)?; if let Some(f) = q.cache.fields.iter().position(|c| c.name == what) { let x = &mut q.fields[f]; x.hidden.clone_from(&hidden); x.only = None; } wb.put_pivot(a, Some(b), q)?; } } }
            Ok(())
        })
    }
    pub(crate) fn pivot_place(&self, name: &str) -> Option<(usize, usize)> { self.sheets.iter().enumerate().find_map(|(s, x)| x.pivots.iter().position(|p| p.name == name).map(|i| (s, i))) }

    /// Reads the data again for this PivotTable and those that share its data, or for all. Returns what could not be refreshed.
    pub(crate) fn refresh_pivots(&mut self, only: Option<(usize, usize)>) -> Result<Vec<String>, String> {
        let first = match only { Some((s, i)) => Some(self.pivot(s, i)?.cache), None => None };
        if self.sheets.iter().all(|s| s.pivots.is_empty()) { return Err("There is no PivotTable to refresh.".into()); }
        let mut missed = Vec::new();
        self.change(only.map_or((0, 0, 0), |(s, i)| (s, self.sheets[s].pivots[i].r, self.sheets[s].pivots[i].c)), |wb| {
            // PivotTables made from the same data share it again afterwards.
            let mut done: Vec<(Arc<Cache>, Arc<Cache>, Vec<Option<usize>>, Data)> = Vec::new();
            for s in 0..wb.sheets.len() { for i in 0..wb.sheets[s].pivots.len() {
                let p = wb.sheets[s].pivots[i].clone();
                if first.as_ref().is_some_and(|f| !(Arc::ptr_eq(f, &p.cache) || only == Some((s, i)))) { continue; }
                if p.fixed.is_some() { missed.push(p.name); continue; }
                if wb.is_protected(s) { if only == Some((s, i)) { return Err("The sheet is protected. Unprotect it first.".into()); } missed.push(p.name); continue; }
                let old = p.cache.clone();
                // A PivotTable that is only kept may still need the data as it is in the file.
                let shared = wb.sheets.iter().flat_map(|s| &s.pivots).any(|q| q.fixed.is_some() && q.cache.part.is_some() && q.cache.part == old.part);
                let mut q = p.clone();
                if done.iter().all(|d| !Arc::ptr_eq(&d.0, &old)) {
                    match wb.pivot_cache(&mut q.source) {
                        Ok(mut c) => { if !shared { c.part.clone_from(&old.part); } let (c, to) = Workbook::regroup(&old, c); done.push((old.clone(), c, to, q.source.clone())); }
                        Err(e) => { if only.is_some() { return Err(e); } missed.push(p.name); continue; }
                    }
                }
                let d = done.iter().find(|d| Arc::ptr_eq(&d.0, &old)).unwrap();
                Workbook::take_cache(&mut q, d.1.clone(), &d.2);
                q.source.clone_from(&d.3);
                wb.put_pivot(s, Some(i), q)?;
            } }
            if done.is_empty() && only.is_none() { return Err("None of the PivotTables could be refreshed.".into()); }
            Ok(())
        })?;
        Ok(missed)
    }
    pub(crate) fn pivot_source(&mut self, s: usize, i: usize, source: &str) -> Result<(), String> {
        let mut p = self.pivot(s, i)?;
        p.source = self.pivot_data(s, source)?;
        let cache = self.pivot_cache(&mut p.source)?;
        let (cache, to) = Workbook::regroup(&p.cache, cache);
        Workbook::take_cache(&mut p, cache, &to);
        self.change((s, p.r, p.c), |wb| wb.put_pivot(s, Some(i), p))
    }
    /// Groups the dates of a field by these periods, in the place where the field stands. No periods ungroups.
    pub(crate) fn group_pivot(&mut self, s: usize, i: usize, field: usize, by: &BTreeSet<By>) -> Result<(), String> {
        let mut p = self.pivot(s, i)?;
        let base = p.fields.get(field).ok_or("Choose a field with dates.")?.base.unwrap_or(field);
        let c = &p.cache.fields[base];
        let (items, date) = match &c.group { Some(g) => (g.raw.as_ref().map_or(&c.items, |r| &r.0), true), None => (&c.items, c.date) };
        if !date || items.iter().any(|v| !matches!(v, Value::Num(_))) { return Err("Only a field in which every row has a date can be grouped.".into()); }
        // Start from the dates as they are.
        let old = p.cache.clone();
        let mut fields = old.fields.clone();
        if let Some((items, of)) = fields[base].group.take().and_then(|g| g.raw) { fields[base] = Column { items, of, date: true, ..fields[base].clone() }; }
        let gone: Vec<bool> = old.fields.iter().enumerate().map(|(k, c)| k != base && c.group.as_ref().is_some_and(|g| g.base == base)).collect();
        let mut to = Vec::new();
        let mut n = 0;
        for g in &gone { to.push(if *g { None } else { n += 1; Some(n - 1) }); }
        let keep = |k: usize| !gone[k];
        fields = fields.into_iter().enumerate().filter(|(k, _)| keep(*k)).map(|x| x.1).collect();
        for c in &mut fields { if let Some(g) = &mut c.group { g.base = to[g.base].unwrap(); } }
        let mut cache = Cache { fields, rows: old.rows, hollow: false, part: old.part.clone(), touched: true };
        let nb = to[base].unwrap();
        let title = |b: By| match b { By::Days => "Days", By::Months => "Months", By::Quarters => "Quarters", By::Years => "Years" };
        let mut made = Vec::new();
        for b in by.iter().rev() {
            let name = format!("{} ({})", title(*b), p.fields[base].name);
            if cache.fields.iter().any(|f| f.name.eq_ignore_ascii_case(&name)) { return Err(format!("A field with the name \u{201c}{name}\u{201d} already exists.")); }
            let x = cache.group(nb, *b, name, false).ok_or("There are no dates to group.")?;
            cache.fields.push(x);
            made.push(cache.fields.len() as i32 - 1);
        }
        let place = |l: &[i32]| l.iter().position(|f| *f >= 0 && (*f as usize == base || gone[*f as usize]));
        let mut asked = false;
        for l in [&mut p.rows, &mut p.cols, &mut p.filters] {
            let at = place(l);
            let mut new: Vec<i32> = Vec::new();
            for (k, f) in l.iter().enumerate() {
                if Some(k) == at && !asked { if made.is_empty() { new.push(nb as i32); } else { new.extend(&made); } asked = true; }
                else if *f == VALUES { new.push(VALUES); }
                else if *f as usize != base { if let Some(t) = to[*f as usize] { new.push(t as i32); } }
            }
            *l = new;
        }
        if !asked { if made.is_empty() { p.rows.push(nb as i32); } else { p.rows.extend(&made); } }
        p.values.retain_mut(|m| to[m.field].map(|n| m.field = n).is_some());
        let mut all: Vec<Field> = cache.fields.iter().map(Workbook::field_of).collect();
        for (k, x) in p.fields.iter().enumerate() { if let Some(n) = to[k] { let y = &mut all[n]; *y = Field { kind: y.kind.clone(), base: y.base, by: y.by, num: y.num.clone(), ..x.clone() }; } }
        all[nb].hidden.clear();
        (p.fields, p.cache) = (all, Arc::new(cache));
        // Others with the same data go on with the data as it was.
        let alone = self.sheets.iter().flat_map(|s| &s.pivots).filter(|q| Arc::ptr_eq(&q.cache, &old) || q.cache.part.is_some() && q.cache.part == old.part).count() <= 1;
        if !alone { Arc::get_mut(&mut p.cache).unwrap().part = None; }
        self.change((s, p.r, p.c), |wb| wb.put_pivot(s, Some(i), p))
    }
    pub(crate) fn move_pivot(&mut self, s: usize, i: usize, to: &str) -> Result<(usize, Rect), String> {
        let (n, a) = crate::xlsx::read_range(to).ok_or("Choose a cell for the PivotTable.")?;
        let at = match n { Some(n) => self.sheet_index(&n).ok_or("That sheet does not exist.")?, None => s };
        let mut p = self.pivot(s, i)?;
        self.change((at, a.r0, a.c0), |wb| {
            if wb.is_protected(at) { return Err("That sheet is protected. Unprotect it first.".into()); }
            // The cells go along with their looks.
            let was = p.area();
            let mut cells = Vec::new();
            wb.sheets[s].each(was, &mut |r, c, x| cells.push((r - was.r0, c - was.c0, x.clone())));
            wb.take_pivot(s, i);
            (p.r, p.c, p.file.touched) = (a.r0 + p.shape.above, a.c0, true);
            if at != s { p.file.part = None; }
            let k = wb.sheets[at].pivots.len();
            wb.put_pivot(at, None, p.clone())?;
            let base = wb.sheets[at].pivots[k].area();
            for (r, c, x) in cells { let k = (base.c0 + c, base.r0 + r); if let Some(y) = wb.sheet_mut(at).cells.get_mut(&k) { y.fmt = x.fmt; } }
            Ok((at, base))
        })
    }
    /// Inside a change: removes a PivotTable with its cells.
    fn take_pivot(&mut self, s: usize, i: usize) {
        let a = self.sheets[s].pivots[i].area();
        self.unlink_all();
        let x = self.sheet_mut(s);
        x.pivots.remove(i);
        x.cells.retain(|(c, r), _| !a.contains(*r, *c));
    }
    pub(crate) fn delete_pivot(&mut self, s: usize, i: usize) -> Result<(), String> {
        let p = self.sheets[s].pivots.get(i).ok_or(GONE)?;
        self.change((s, p.r, p.c), |wb| { wb.take_pivot(s, i); wb.drop_slicers(); Ok(()) })
    }
    /// Inside a change: PivotTables that lie wholly in an area go with it.
    pub(crate) fn clear_pivots(&mut self, s: usize, a: Rect) {
        while let Some(i) = self.sheets[s].pivots.iter().position(|p| { let b = p.area(); a.contains(b.r0, b.c0) && a.contains(b.r1, b.c1) }) { self.take_pivot(s, i); }
        self.drop_slicers();
    }

    /// A new sheet with the rows of the data behind a value.
    pub(crate) fn pivot_detail(&mut self, s: usize, r: u32, c: u32) -> Result<(usize, Rect), String> {
        let none = "Select a value in a PivotTable first.";
        let i = self.sheets[s].pivots.iter().position(|p| p.area().contains(r, c)).ok_or(none)?;
        let p = self.pivot(s, i)?;
        let (Some(y), Some(x)) = ((r).checked_sub(p.r + p.shape.heads), c.checked_sub(p.c + p.shape.labels)) else { return Err(none.into()) };
        let g = p.grid();
        let (Some(row), Some(col)) = (g.rows.get(y as usize), g.cols.get(x as usize)) else { return Err(none.into()) };
        if p.values.is_empty() || row.kind == Kind::Head(false) { return Err(none.into()); }
        let mut rows = Vec::new();
        p.work(&mut |n, a, b| if a.contains(&row.node) && b.contains(&col.node) { rows.push(n) });
        if rows.is_empty() { return Err("There are no rows behind this cell.".into()); }
        let fields: Vec<usize> = (0..p.cache.fields.len()).filter(|f| p.cache.fields[*f].group.as_ref().is_none_or(|g| g.raw.is_some())).collect();
        self.change((s, r, c), |wb| {
            wb.new_sheet_at(s, "Detail");
            let x = wb.sheet_mut(s);
            for (j, f) in fields.iter().enumerate() {
                let c = &p.cache.fields[*f];
                let mut wide = c.name.chars().count();
                x.cells.insert((j as u32, 0), Cell { input: value::literal_input(&Value::Text(c.name.clone()), &Format::default()), value: Value::Text(c.name.clone()), ..Cell::default() });
                for (k, n) in rows.iter().enumerate() {
                    let v = p.cache.raw(*f, *n).clone();
                    if v == Value::Empty { continue; }
                    let fmt = if matches!(v, Value::Num(_)) { c.num.clone() } else { Format::default() };
                    if k < 500 { wide = wide.max(value::display(&v, &fmt).chars().count()); }
                    x.cells.insert((j as u32, k as u32 + 1), Cell { input: value::literal_input(&v, &fmt), value: v, fmt, ..Cell::default() });
                }
                x.widths.insert(j as u32, (wide as f64 * 7.3 + 34.0).clamp(48.0, 420.0));
            }
            let a = Rect { r0: 0, c0: 0, r1: rows.len() as u32, c1: fields.len() as u32 - 1 };
            wb.add_list(s, a, false);
            Ok((s, a))
        })
    }
}
