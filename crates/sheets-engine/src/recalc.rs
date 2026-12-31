//! Keeps results up to date: remembers which formulas use which cells, and recalculates only what a change reaches.
use crate::eval::{Cache, Ctx, Val};
use crate::formula::{self, Expr, Part};
use crate::functions;
use crate::value::{ErrorKind, Value};
use crate::workbook::{now_serial, Cell, Hasher, Key, Rect, Workbook, MAX_COLS, MAX_ROWS};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

type Map<K, V> = HashMap<K, V, Hasher>;
/// Areas up to this many blocks of rows are found by block; taller ones by column.
const BLOCK: u32 = 8;
const TALL: u32 = 8;
const WIDE: u32 = 64;

#[derive(Default)]
struct Area { sheet: usize, rect: Option<Rect>, users: Vec<Key> }
#[derive(Default)]
pub(crate) struct Graph {
    ready: bool,
    /// Formulas that use one cell.
    single: Map<Key, Vec<Key>>,
    /// Each different area is kept once, however many formulas use it.
    areas: Vec<Area>,
    ids: Map<(usize, u32, u32, u32, u32), u32>,
    blocks: Map<(usize, u32, u32), Vec<u32>>,
    tall: Map<(usize, u32), Vec<u32>>,
    wide: Vec<u32>,
    volatile: HashSet<Key, Hasher>,
    dynamic: HashSet<Key, Hasher>,
    /// Formulas that fill other cells as well.
    arrays: HashSet<Key, Hasher>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Node { Cell(Key), Area(u32) }

impl Graph {
    fn clear(&mut self) { *self = Graph::default(); }
    fn uses(&self, k: Key, f: &mut impl FnMut(Node)) {
        let (s, r, c) = k;
        if let Some(l) = self.single.get(&k) { l.iter().for_each(|k| f(Node::Cell(*k))); }
        let mut areas = |l: &[u32]| for &i in l {
            let a = &self.areas[i as usize];
            if a.sheet == s && a.rect.is_some_and(|a| a.contains(r, c)) { f(Node::Area(i)); }
        };
        if let Some(l) = self.blocks.get(&(s, r >> BLOCK, c)) { areas(l); }
        if let Some(l) = self.tall.get(&(s, c)) { areas(l); }
        areas(&self.wide);
    }
    fn add(&mut self, k: Key, s: usize, a: Rect) {
        if a.r0 == a.r1 && a.c0 == a.c1 { self.single.entry((s, a.r0, a.c0)).or_default().push(k); return; }
        let id = *self.ids.entry((s, a.r0, a.c0, a.r1, a.c1)).or_insert_with(|| {
            let id = self.areas.len() as u32;
            self.areas.push(Area { sheet: s, rect: Some(a), users: vec![] });
            if a.cols() > WIDE { self.wide.push(id); }
            else if (a.r1 >> BLOCK) - (a.r0 >> BLOCK) >= TALL { for c in a.c0..=a.c1 { self.tall.entry((s, c)).or_default().push(id); } }
            else { for b in a.r0 >> BLOCK..=a.r1 >> BLOCK { for c in a.c0..=a.c1 { self.blocks.entry((s, b, c)).or_default().push(id); } } }
            id
        });
        self.areas[id as usize].users.push(k);
    }
    fn drop(&mut self, k: Key, s: usize, a: Rect) {
        let out = |l: &mut Vec<Key>| if let Some(i) = l.iter().position(|x| *x == k) { l.swap_remove(i); };
        if a.r0 == a.r1 && a.c0 == a.c1 { if let Some(l) = self.single.get_mut(&(s, a.r0, a.c0)) { out(l); } return; }
        if let Some(id) = self.ids.get(&(s, a.r0, a.c0, a.r1, a.c1)) { out(&mut self.areas[*id as usize].users); }
    }
}

impl Workbook {
    /// The cells a formula reads, with names followed to what they stand for.
    fn reads(&self, k: Key, e: &Expr, depth: u32, area: &mut dyn FnMut(usize, Rect), func: &mut dyn FnMut(&str)) {
        let mut names = Vec::new();
        formula::parts(e, &mut |p| match p {
            Part::Area(a) => { if let Some(s) = a.sheet.as_ref().map_or(Some(k.0), |n| self.sheet_index(n)) { area(s, a.rect()); } }
            Part::Name(n) => names.push(n),
            Part::Func(n) => { if functions::spec(n).is_none() { names.push(n); } func(n) }
        });
        if depth < 8 { for n in names { if let Some(e) = self.name_expr(n, k.0) { self.reads(k, &e, depth + 1, area, func); } } }
    }

    fn link(&mut self, k: Key, e: &Expr, on: bool) {
        let mut g = std::mem::take(&mut self.graph);
        let (mut vol, mut dynamic) = (false, false);
        let mut list = Vec::new();
        self.reads(k, e, 0, &mut |s, a| list.push((s, a)), &mut |n| { vol |= functions::volatile(n) || matches!(n, "SUBTOTAL" | "AGGREGATE"); dynamic |= functions::dynamic(n); });
        for (s, a) in list { if on { g.add(k, s, a) } else { g.drop(k, s, a) } }
        if on { if vol { g.volatile.insert(k); } if dynamic { g.dynamic.insert(k); } }
        else { g.volatile.remove(&k); g.dynamic.remove(&k); g.arrays.remove(&k); }
        self.graph = g;
    }

    /// Recalculates every formula, each one after the formulas it depends on.
    pub(crate) fn recalc(&mut self) {
        self.graph.clear();
        self.extents = self.sheets.iter().map(|s| s.used().map_or((0, 0), |u| (u.r1, u.c1))).collect();
        let mut formulas: Vec<(Key, Arc<Expr>)> = Vec::new();
        let mut owners = Vec::new();
        for (s, sheet) in self.sheets.iter().enumerate() {
            for (&(c, r), cell) in &sheet.cells {
                if let Some(f) = &cell.formula { formulas.push(((s, r, c), f.clone())); }
                if cell.array.is_some() { owners.push((s, r, c)); }
            }
        }
        for (k, e) in &formulas { self.link(*k, e, true); }
        self.graph.arrays.extend(owners);
        self.graph.ready = true;
        self.run_from(formulas.into_iter().map(|f| f.0).collect());
    }

    /// Call before and after cells change, so that the links match the formulas.
    pub(crate) fn relink(&mut self, k: Key, on: bool) {
        if !self.graph.ready { return; }
        if on { if let Some(x) = self.extents.get_mut(k.0) { *x = (x.0.max(k.1), x.1.max(k.2)); } }
        if let Some(e) = self.cell(k).and_then(|x| x.formula.clone()) { self.link(k, &e, on); }
    }
    pub(crate) fn unlink_all(&mut self) { self.graph.clear(); }

    /// Recalculates after these cells changed.
    pub(crate) fn recalc_cells(&mut self, changed: &[Key]) {
        if !self.graph.ready || changed.len() > crate::workbook::MANY { return self.recalc(); }
        let mut seeds: Vec<Key> = changed.to_vec();
        // Lists that were in the way of these cells, or wait for them to be free, are laid out again.
        for k in &self.graph.arrays {
            let blocked = *self.value(*k) == Value::Err(ErrorKind::Spill);
            let area = self.spill_of(*k);
            if blocked || area.is_some_and(|a| changed.iter().any(|x| x.0 == k.0 && a.contains(x.1, x.2))) { seeds.push(*k); }
        }
        self.run_from(seeds);
    }
    /// After a change to what is shown only: totals of visible rows and the like.
    pub(crate) fn recalc_volatile(&mut self) { if self.graph.ready { self.run_from(vec![]); } else { self.recalc(); } }

    fn run_from(&mut self, mut seeds: Vec<Key>) {
        seeds.extend(self.graph.volatile.iter().copied());
        let now = now_serial();
        let cache = Cache::default();
        cache.seed.set(now.to_bits() ^ self.next_state.wrapping_mul(0x9E37_79B9));
        for round in 0..8 {
            if seeds.is_empty() { break; }
            let round_cache = Cache::default();
            round_cache.seed.set(cache.seed.get().wrapping_add(round));
            let cache = round_cache;
            let grown = self.pass(&seeds, now, &cache);
            seeds = grown;
            // Where OFFSET and INDIRECT point is known only while calculating, so check them once more.
            if round < 7 {
                for k in self.graph.dynamic.clone() {
                    let Some(e) = self.cell(k).and_then(|x| x.formula.clone()) else { continue };
                    if let Val::One(v) = Ctx::new(self, k.0, (k.1, k.2), now, &cache).run(&e) { if v != *self.value(k) { seeds.push(k); } }
                }
            }
        }
    }

    /// One round. Returns cells that lists newly fill or leave, whose users may have been too early.
    fn pass(&mut self, seeds: &[Key], now: f64, cache: &Cache) -> Vec<Key> {
        let mut index: Map<Node, u32> = Map::default();
        let mut nodes: Vec<Node> = Vec::new();
        let mut edges: Vec<(u32, u32)> = Vec::new();
        for k in seeds {
            let n = Node::Cell(*k);
            if !index.contains_key(&n) { index.insert(n, nodes.len() as u32); nodes.push(n); }
        }
        let g = std::mem::take(&mut self.graph);
        let mut i = 0;
        while i < nodes.len() {
            let node = nodes[i];
            let mut found = Vec::new();
            match node {
                Node::Area(a) => found.extend(g.areas[a as usize].users.iter().map(|k| Node::Cell(*k))),
                Node::Cell(k) => match if g.arrays.contains(&k) { self.spill_of(k) } else { None } {
                    Some(a) => for x in a.keys(k.0) { g.uses(x, &mut |n| found.push(n)); },
                    None => g.uses(k, &mut |n| found.push(n)),
                },
            }
            for n in found {
                let id = *index.entry(n).or_insert_with(|| { nodes.push(n); nodes.len() as u32 - 1 });
                edges.push((i as u32, id));
            }
            i += 1;
        }
        self.graph = g;
        // The edges are already in order of their first node.
        let mut start = vec![0u32; nodes.len() + 1];
        let mut waiting = vec![0u32; nodes.len()];
        for (a, b) in &edges { start[*a as usize + 1] += 1; waiting[*b as usize] += 1; }
        for i in 0..nodes.len() { start[i + 1] += start[i]; }
        let mut ready: Vec<u32> = (0..nodes.len() as u32).filter(|i| waiting[*i as usize] == 0).collect();
        let mut moved = Vec::new();
        while let Some(i) = ready.pop() {
            if let Node::Cell(k) = nodes[i as usize] { self.work_out(k, now, cache, &mut moved); }
            for e in start[i as usize]..start[i as usize + 1] {
                let d = edges[e as usize].1 as usize;
                waiting[d] -= 1;
                if waiting[d] == 0 { ready.push(d as u32); }
            }
        }
        // Whatever still waits is part of a loop, or depends on one.
        for (i, n) in nodes.iter().enumerate() {
            let Node::Cell(k) = *n else { continue };
            if waiting[i] > 0 && self.cell(k).is_some_and(|x| x.formula.is_some()) {
                self.lay_out(k, None, &mut moved);
                self.sheet_mut(k.0).cells.get_mut(&(k.2, k.1)).unwrap().value = Value::Err(ErrorKind::Circular);
            }
        }
        moved
    }

    fn work_out(&mut self, k: Key, now: f64, cache: &Cache, moved: &mut Vec<Key>) {
        let Some(e) = self.cell(k).and_then(|x| x.formula.clone()) else { return };
        let ctx = Ctx::new(self, k.0, (k.1, k.2), now, cache);
        let v = ctx.run(&e);
        let arrayed = ctx.arrayed.get();
        let had = self.cell(k).unwrap().array.is_some();
        match v {
            Val::Grid(g) => self.lay_out(k, Some(g), moved),
            Val::One(v) => {
                if had { self.lay_out(k, None, moved); }
                let cell = self.sheet_mut(k.0).cells.get_mut(&(k.2, k.1)).unwrap();
                cell.value = v;
                cell.array = arrayed.then_some((1, 1));
                if arrayed { self.graph.arrays.insert(k); }
            }
            Val::Area(..) | Val::Fn(_) => {}
        }
    }

    /// Writes a list into the cells from `k` on, after clearing the one that was there.
    fn lay_out(&mut self, k: Key, g: Option<crate::eval::Grid>, moved: &mut Vec<Key>) {
        let (s, r, c) = k;
        let old = self.spill_of(k);
        let fits = |g: &crate::eval::Grid| u64::from(r) + u64::from(g.h) <= MAX_ROWS.into() && u64::from(c) + u64::from(g.w) <= MAX_COLS.into();
        let free = g.as_ref().is_none_or(|g| fits(g) && {
            let mut free = true;
            self.sheets[s].each(Rect { r0: r, c0: c, r1: r + g.h - 1, c1: c + g.w - 1 }, &mut |i, j, x| if (i, j) != (r, c) && (!x.input.is_empty() || x.spilled.is_some_and(|o| o != (c, r))) { free = false; });
            free
        });
        let blocked = g.is_some() && !free;
        let g = g.filter(|_| free);
        let new = g.as_ref().map(|g| Rect { r0: r, c0: c, r1: r + g.h - 1, c1: c + g.w - 1 });
        if let Some(o) = old {
            for (_, i, j) in o.keys(s) {
                if (i, j) == (r, c) || new.is_some_and(|n| n.contains(i, j)) { continue; }
                let cells = &mut self.sheet_mut(s).cells;
                if let Some(x) = cells.get_mut(&(j, i)).filter(|x| x.spilled == Some((c, r))) {
                    x.spilled = None;
                    x.value = Value::Empty;
                    if x.is_blank() { cells.remove(&(j, i)); }
                    moved.push((s, i, j));
                }
            }
        }
        if let (Some(g), Some(n)) = (g, new) {
            let (h, w) = (g.h, g.w);
            for ((_, i, j), v) in n.keys(s).zip(g.v) {
                let x = self.sheet_mut(s).cells.entry((j, i)).or_default();
                x.value = v;
                if (i, j) != (r, c) { x.spilled = Some((c, r)); if old.is_none_or(|o| !o.contains(i, j)) { moved.push((s, i, j)); } }
            }
            self.sheet_mut(s).cells.get_mut(&(c, r)).unwrap().array = Some((h, w));
            self.graph.arrays.insert(k);
            self.extents[s] = (self.extents[s].0.max(n.r1), self.extents[s].1.max(n.c1));
        } else if let Some(x) = self.sheet_mut(s).cells.get_mut(&(c, r)) {
            x.array = None;
            if blocked { x.value = Value::Err(ErrorKind::Spill); self.graph.arrays.insert(k); } else { self.graph.arrays.remove(&k); }
        }
    }

    /// The cells filled by the formula in `k`, if it fills more than its own.
    pub(crate) fn spill_of(&self, k: Key) -> Option<Rect> {
        let (h, w) = self.cell(k)?.array?;
        (h * w > 1).then(|| Rect { r0: k.1, c0: k.2, r1: k.1 + h - 1, c1: k.2 + w - 1 })
    }
    /// The last used row and column.
    pub(crate) fn extent(&self, s: usize) -> (u32, u32) { self.extents.get(s).copied().unwrap_or((MAX_ROWS - 1, MAX_COLS - 1)) }

    /// Works out a formula that is not in a cell, as if it stood at `k`.
    pub(crate) fn work(&self, k: Key, e: &Expr) -> Value {
        let cache = Cache::default();
        match Ctx::new(self, k.0, (k.1, k.2), now_serial(), &cache).run(e) { Val::One(v) => v, Val::Grid(g) => g.v[0].clone(), _ => Value::Empty }
    }
    /// The value a formula would give, for the function dialog and the hint while typing.
    pub fn try_formula(&self, k: Key, f: &str) -> Result<String, String> {
        self.check_sheet(k.0)?;
        let e = formula::parse(f.strip_prefix('=').unwrap_or(f))?;
        Ok(crate::value::display(&self.work(k, &e), &Default::default()))
    }
}
impl Cell { pub(crate) fn typed(mut self) -> Self { if self.spilled.take().is_some() { self.value = Value::Empty; } self.array = None; self } }
