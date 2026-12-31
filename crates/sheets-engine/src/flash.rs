//! Flash Fill: finds how examples were made from the columns beside them, and does the same for the other rows.
//! An answer is put together from pieces: parts of the texts in the row, and fixed text between them.
//! Of all ways that fit the examples the simplest is taken, so the same examples always give the same result.
use crate::extras::Done;
use crate::value::Value;
use crate::workbook::{Cell, Rect, Workbook};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

const MARKS: [char; 12] = [' ', ',', ';', '-', '_', '/', '.', '@', ':', '|', '\\', '\t'];
/// The part of a text that is used. Numbers count from the start, or from the end when negative.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part { Whole, Field(char, i32), Word(i32), Run(Run, i32), Digits, Letters, Without(char), Before(char), After(char), Between(char, char) }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Run { Digits, Number, Letters }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cut { All, First(usize), Last(usize), Middle(usize, usize) }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Case { Same, Lower, Upper, Title }
#[derive(Clone, Copy, Debug)]
struct Pick { col: usize, part: Part, cut: Cut, case: Case }
#[derive(Clone, Debug)]
enum Piece { Text(String), Pick(Pick) }

fn nth<'a>(mut l: impl DoubleEndedIterator<Item = &'a str>, k: i32) -> Option<&'a str> { if k < 0 { l.nth_back((-k - 1) as usize) } else { l.nth(k as usize) } }
fn runs(s: &str, of: Run) -> Vec<&str> {
    let fits = |c: char| match of { Run::Letters => c.is_alphabetic(), Run::Digits => c.is_ascii_digit(), Run::Number => c.is_ascii_digit() || c == '.' || c == ',' };
    s.split(|c| !fits(c)).map(|x| if of == Run::Number { x.trim_matches(['.', ',']) } else { x }).filter(|x| !x.is_empty()).collect()
}
fn part(s: &str, p: Part) -> Option<String> {
    let some = |x: &str| Some(x.trim().to_string()).filter(|x| !x.is_empty());
    match p {
        Part::Whole => some(s),
        Part::Field(d, k) => if s.contains(d) { some(nth(s.split(d).filter(|x| d != ' ' || !x.is_empty()), k)?) } else { None },
        Part::Word(k) => some(nth(s.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()), k)?),
        Part::Run(r, k) => some(nth(runs(s, r).into_iter(), k)?),
        Part::Digits => some(&s.chars().filter(char::is_ascii_digit).collect::<String>()),
        Part::Letters => some(&s.chars().filter(|c| c.is_alphabetic()).collect::<String>()),
        Part::Without(d) => if s.contains(d) { some(&s.replace(d, "")) } else { None },
        Part::Before(d) => some(s.rsplit_once(d)?.0),
        Part::After(d) => some(s.split_once(d)?.1),
        Part::Between(a, b) => some(s.split_once(a)?.1.split_once(b)?.0),
    }
}
fn cased(s: &str, c: Case) -> String {
    match c {
        Case::Same => s.into(), Case::Lower => s.to_lowercase(), Case::Upper => s.to_uppercase(),
        Case::Title => { let mut first = true; s.chars().flat_map(|c| { let l: Vec<char> = if first { c.to_uppercase().collect() } else { c.to_lowercase().collect() }; first = !c.is_alphanumeric(); l }).collect() }
    }
}
fn cut(s: String, c: Cut) -> Option<String> {
    let n = if c == Cut::All { 0 } else { s.chars().count() };
    match c {
        Cut::All => Some(s),
        Cut::First(k) => (k <= n).then(|| s.chars().take(k).collect()),
        Cut::Last(k) => (k <= n).then(|| s.chars().skip(n - k).collect()),
        Cut::Middle(a, b) => (b <= n).then(|| s.chars().skip(a).take(b - a).collect()),
    }
}
impl Pick { fn of(&self, row: &[String]) -> Option<String> { Some(cased(&cut(part(&row[self.col], self.part)?, self.cut)?, self.case)) } }

/// Every piece worth trying for this row, with its cost: the plainer, the cheaper.
fn picks(row: &[String]) -> Vec<(u32, Pick)> {
    let mut out = Vec::new();
    for (col, s) in row.iter().enumerate() {
        if s.is_empty() || s.chars().count() > 300 { continue; }
        let mut parts = vec![(100, Part::Whole), (215, Part::Digits), (235, Part::Letters)];
        // Last is as plain as first; the second from the end is less so than the second from the start.
        let at = |n: usize| (0..n.min(8) as i32).flat_map(|k| [(k as u32 * 10, k), (k as u32 * 30, -k - 1)]);
        for d in MARKS.into_iter().filter(|d| s.contains(*d)) {
            let dear = if d == ' ' { 0 } else { 5 };
            for (c, k) in at(s.split(d).count()) { parts.push((200 + dear + c, Part::Field(d, k))); }
            parts.extend([(220 + dear, Part::Before(d)), (220 + dear, Part::After(d)), (240 + dear, Part::Without(d))]);
        }
        for (c, k) in at(s.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).count()) { parts.push((210 + c, Part::Word(k))); }
        for (r, dear) in [(Run::Digits, 190), (Run::Number, 195), (Run::Letters, 230)] { for (c, k) in at(runs(s, r).len()) { parts.push((dear + c, Part::Run(r, k))); } }
        for (a, b) in [('(', ')'), ('[', ']'), ('<', '>'), ('"', '"')] { parts.push((200, Part::Between(a, b))); }
        for (cost, p) in parts {
            let Some(v) = part(s, p) else { continue };
            let n = v.chars().count();
            let mut cuts = vec![(0, Cut::All)];
            for k in 1..n.min(13) { cuts.extend([(160 + 10 * k as u32, Cut::First(k)), (280 + 10 * k as u32, Cut::Last(k))]); }
            if matches!(p, Part::Whole | Part::Digits) && n <= 40 { for a in 1..n { for b in a + 1..n { cuts.push((400, Cut::Middle(a, b))); } } }
            for (more, c) in cuts {
                // One digit out of many is more likely fixed text that happens to occur there.
                let more = more + if matches!(c, Cut::First(1) | Cut::Last(1)) && cut(v.clone(), c).is_some_and(|x| x.chars().all(|c| c.is_ascii_digit())) || matches!(c, Cut::Middle(a, b) if b - a == 1) { 900 } else { 0 };
                for (dear, case) in [(0, Case::Same), (30, Case::Lower), (30, Case::Upper), (35, Case::Title)] { out.push((cost + more + dear, Pick { col, part: p, cut: c, case })); }
            }
        }
    }
    out
}

/// The cheapest way to make every answer from its row. `others` are more rows, to prefer pieces that exist there too.
fn learn(rows: &[Vec<String>], answers: &[String], others: &[Vec<String>]) -> Option<Vec<Piece>> {
    let mut known: HashMap<Vec<String>, (u32, Pick)> = HashMap::new();
    for (cost, p) in picks(&rows[0]) {
        let Some(v) = p.of(&rows[0]).filter(|v| !v.is_empty() && answers[0].contains(v.as_str())) else { continue };
        let mut all = vec![v];
        for (r, a) in rows.iter().zip(answers).skip(1) { match p.of(r) { Some(v) if !v.is_empty() && a.contains(v.as_str()) => all.push(v), _ => break } }
        if all.len() < rows.len() { continue; }
        let missing = others.iter().filter(|r| p.of(r).is_none()).count();
        let cost = cost + p.col as u32 + if others.is_empty() { 0 } else { (60 * missing / others.len()) as u32 };
        let old = known.entry(all).or_insert((cost, p));
        if cost < old.0 { *old = (cost, p); }
    }
    let mut known: Vec<(Vec<String>, (u32, Pick))> = known.into_iter().collect();
    known.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.0.cmp(&b.0)));
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    // A shortest path through the answers. What came last matters: letters typed against a piece are unlikely to be fixed text.
    type Spot = (Vec<usize>, u8);
    let mut best: HashMap<Spot, (u32, Option<(Spot, Option<usize>)>)> = HashMap::new();
    let mut heap = BinaryHeap::new();
    let start: Spot = (vec![0; rows.len()], 0);
    best.insert(start.clone(), (0, None));
    heap.push(Reverse((0u32, start)));
    let end = loop {
        let Reverse((cost, spot)) = heap.pop()?;
        if cost > best[&spot].0 { continue; }
        let rest: Vec<&str> = spot.0.iter().zip(answers).map(|(p, a)| &a[*p..]).collect();
        if rest.iter().all(|r| r.is_empty()) { break spot; }
        if best.len() > 20_000 { return None; }
        let mut go = |cost: u32, to: Spot, by: Option<usize>| if best.get(&to).is_none_or(|b| cost < b.0) { best.insert(to.clone(), (cost, Some((spot.clone(), by)))); heap.push(Reverse((cost, to))); };
        let c = rest[0].chars().next();
        if let Some(c) = c.filter(|c| rest.iter().all(|r| r.starts_with(*c))) {
            let letter = c.is_alphanumeric();
            let dear = if !letter { 100 } else if spot.1 == 2 { 1200 } else { 600 };
            go(cost + dear, (spot.0.iter().map(|p| p + c.len_utf8()).collect(), u8::from(letter)), None);
        }
        for (k, (v, (dear, _))) in known.iter().enumerate() {
            if !rest.iter().zip(v).all(|(r, v)| r.starts_with(v.as_str())) { continue; }
            let glued = spot.1 == 1 && word(v[0].chars().next());
            go(cost + dear + if glued { 600 } else { 0 }, (spot.0.iter().zip(v).map(|(p, v)| p + v.len()).collect(), if word(v[0].chars().last()) { 2 } else { 0 }), Some(k));
        }
    };
    let (mut at, mut out) = (end, Vec::new());
    while let Some((from, by)) = best[&at].1.clone() {
        let text = &answers[0][from.0[0]..at.0[0]];
        match (by, out.last_mut()) {
            (Some(k), _) => out.push(Piece::Pick(known[k].1.1)),
            (None, Some(Piece::Text(t))) => t.insert_str(0, text),
            (None, _) => out.push(Piece::Text(text.into())),
        }
        at = from;
    }
    out.reverse();
    // One example that is mostly fixed text says too little.
    let taken: Vec<String> = out.iter().filter_map(|p| if let Piece::Pick(p) = p { p.of(&rows[0]) } else { None }).collect();
    let fixed: usize = out.iter().map(|p| if let Piece::Text(t) = p { t.chars().filter(|c| c.is_alphanumeric()).count() } else { 0 }).sum();
    let sure = !taken.is_empty() && (rows.len() > 1 || taken.iter().any(|t| t.chars().count() > 1) || fixed <= taken.len());
    sure.then_some(out)
}
fn make(row: &[String], how: &[Piece]) -> Option<String> { how.iter().map(|p| match p { Piece::Text(t) => Some(t.clone()), Piece::Pick(p) => p.of(row) }).collect() }

/// Finds one way that fits all examples, starting from a few and adding those that do not fit yet.
fn solve(rows: &[Vec<String>], answers: &[String], others: &[Vec<String>]) -> Option<Vec<Piece>> {
    let mut used: Vec<usize> = Vec::new();
    for i in 0..rows.len() { if used.len() < 3 && !used.iter().any(|u| rows[*u] == rows[i]) { used.push(i); } }
    loop {
        let how = learn(&used.iter().map(|i| rows[*i].clone()).collect::<Vec<_>>(), &used.iter().map(|i| answers[*i].clone()).collect::<Vec<_>>(), others)?;
        match (0..rows.len()).find(|i| make(&rows[*i], &how).as_ref() != Some(&answers[*i])) {
            None => return Some(how),
            Some(i) => { if used.contains(&i) || used.len() > 7 { return None; } used.push(i); }
        }
    }
}

impl Workbook {
    /// Fills the empty cells of a column in the way of the ones that are filled in.
    pub(crate) fn flash(&mut self, s: usize, r: u32, c: u32) -> Result<Done, String> {
        const NONE: &str = "Type an example of the result first, in the column next to the data it comes from.";
        let list = self.list_at(s, r, c).map(|i| self.sheets[s].lists[i].clone());
        let mut a = match &list { Some(l) => Rect { r1: l.end(), ..l.rect }, None => self.region(s, r, c) };
        // Below the last entry the cell itself is empty and belongs to no list yet.
        if a.r0 == a.r1 || a.c0 == a.c1 { return Err(NONE.into()); }
        a.c0 = a.c0.max(c.saturating_sub(20));
        a.c1 = a.c1.min(c + 20);
        // The nearest columns first, those on the left before those on the right.
        let mut cols: Vec<u32> = (a.c0..=a.c1).filter(|x| *x != c).collect();
        cols.sort_by_key(|x| (x.abs_diff(c), *x > c));
        let row = |wb: &Self, r: u32| cols.iter().map(|c| wb.display((s, r, *c)).trim().to_string()).collect::<Vec<_>>();
        let top = a.r0 + u32::from(list.is_some());
        let (mut given, mut gaps) = (Vec::new(), Vec::new());
        for r in top..=a.r1 {
            if self.filtered_out(s, r) { continue; }
            let from = row(self, r);
            if from.iter().all(String::is_empty) { continue; }
            match self.cell((s, r, c)) {
                Some(x) if x.formula.is_some() => {}
                Some(x) if x.value != Value::Empty => given.push((r, from, self.display((s, r, c)).trim().to_string())),
                // An empty first row is a missing heading.
                _ => if r > a.r0 { gaps.push((r, from)); }
            }
        }
        if given.is_empty() { return Err(NONE.into()); }
        if gaps.is_empty() { return Err("There are no empty cells to fill in this column.".into()); }
        let others: Vec<Vec<String>> = gaps.iter().take(50).map(|g| g.1.clone()).collect();
        let try_ = |g: &[(u32, Vec<String>, String)]| if g.iter().any(|g| g.2.chars().count() > 300) { None } else { solve(&g.iter().map(|g| g.1.clone()).collect::<Vec<_>>(), &g.iter().map(|g| g.2.clone()).collect::<Vec<_>>(), &others) };
        // The first row may hold headings instead of an example.
        let how = try_(&given).or_else(|| if given.len() > 1 && given[0].0 == a.r0 { given.remove(0); try_(&given) } else { None })
            .ok_or("No pattern fits all the examples. Check them, or type one or two more next to the data.")?;
        let numbers = given.iter().any(|g| matches!(self.value((s, g.0, c)), Value::Num(_)));
        let look = self.format((s, given[0].0, c));
        let made: Vec<(u32, String)> = gaps.iter().filter_map(|(r, from)| Some((*r, make(from, &how)?))).filter(|m| !m.1.is_empty()).collect();
        let left = gaps.len() - made.len();
        let (Some(first), Some(last)) = (made.first().map(|m| m.0), made.last().map(|m| m.0)) else { return Err("The pattern of the examples fits none of the other rows.".into()) };
        self.change((s, r, c), |wb| {
            for (r, t) in &made {
                let own = wb.format((s, *r, c));
                let mut x = if numbers && !t.starts_with('=') { wb.entry((s, *r, c), t) } else { Cell { input: t.clone(), value: Value::Text(t.clone()), ..Cell::default() } };
                x.fmt = if own != Default::default() { own } else { look.clone() };
                wb.put((s, *r, c), Some(x));
            }
            Ok(())
        })?;
        let cells = |n: usize| format!("{n} {}", if n == 1 { "cell" } else { "cells" });
        Ok(Done { text: if left == 0 { format!("Filled {}", cells(made.len())) } else { format!("Filled {}. {} did not fit the pattern and stayed empty.", cells(made.len()), cells(left)) }, area: Some(Rect { r0: first, r1: last, c0: c, c1: c }), sheet: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Learns from the first `n` lines, "source|source => answer", and must get the others right.
    fn check(n: usize, lines: &[&str]) {
        let all: Vec<(Vec<String>, String)> = lines.iter().map(|l| { let (a, b) = l.split_once(" => ").unwrap(); (a.split('|').map(String::from).collect(), b.into()) }).collect();
        let others: Vec<_> = all[n..].iter().map(|x| x.0.clone()).collect();
        let how = solve(&all[..n].iter().map(|x| x.0.clone()).collect::<Vec<_>>(), &all[..n].iter().map(|x| x.1.clone()).collect::<Vec<_>>(), &others).unwrap_or_else(|| panic!("no pattern for {lines:?}"));
        for (from, to) in &all { assert_eq!(make(from, &how).as_deref(), Some(to.as_str()), "{how:?}"); }
    }
    #[test]
    fn patterns() {
        check(1, &["Ana Pop => Ana", "Ion Marin => Ion", "Maria Elena Stan => Maria"]);
        check(1, &["Ana Pop => Pop", "Ion Marin => Marin", "Maria Elena Stan => Stan"]);
        check(1, &["Ana|Pop => Ana Pop", "Ion|Marin => Ion Marin", "Maria Elena|Stan => Maria Elena Stan"]);
        check(1, &["Ana|Pop => Pop, Ana", "Ion|Marin => Marin, Ion"]);
        check(1, &["Pop, Ana => Ana Pop", "Marin, Ion => Ion Marin"]);
        check(1, &["Ana Pop => AP", "Ion Marin => IM"]);
        check(1, &["Ana Pop => A. Pop", "Ion Marin => I. Marin"]);
        check(1, &["ana pop => Ana Pop", "ION MARIN => Ion Marin"]);
        check(1, &["Ana Pop => ANA POP", "Ion Marin => ION MARIN"]);
        check(1, &["Ana|Pop => ana.pop@firma.ro", "Ion|Marin => ion.marin@firma.ro"]);
        check(1, &["ana.pop@firma.ro => ana.pop", "ion@site.com => ion"]);
        check(1, &["ana.pop@firma.ro => firma.ro", "ion@site.com => site.com"]);
        check(1, &["Order 45 shipped => 45", "Order 1207 shipped => 1207", "Order 3 late => 3"]);
        check(1, &["0740123456 => 0740 123 456", "0751987654 => 0751 987 654"]);
        check(1, &["740123456 => 0740 123 456", "751987654 => 0751 987 654"]);
        check(1, &["(074) 012-3456 => 0740123456", "(021) 555-1234 => 0215551234"]);
        check(1, &["2024-03-09 => 09.03.2024", "2023-11-25 => 25.11.2023"]);
        check(1, &["Ana (Cluj Napoca) => Cluj Napoca", "Ion (Iasi) => Iasi"]);
        check(1, &["AB12 => AB", "XYZ7 => XYZ"]);
        check(1, &["12.50 lei => 12.50", "7 lei => 7", "1,200.00 lei => 1,200.00"]);
        check(1, &["Ana Pop => Dl. Pop", "Ion Marin => Dl. Marin"]);
        check(2, &["Ana Maria Pop => Ana Maria", "Ion Marin => Ion", "Ioan Dan Vlad Popa => Ioan Dan Vlad"]);
        check(2, &["Ana Pop => EMP-A", "Ion Marin => EMP-I", "Dan Stan => EMP-D"]);
        check(1, &["Țepeș Șerban => șerban", "Ăla Îngerul => îngerul"]);
    }
    #[test]
    fn refuses() {
        let row = |s: &str| vec![s.to_string()];
        assert!(solve(&[row("Ana Pop")], &["blue".into()], &[]).is_none());
        assert!(solve(&[row("Ana Pop"), row("Ion Marin")], &["Ana".into(), "Marin".into()], &[]).is_none());
        assert!(solve(&[row("Ana Pop"), row("Ion Marin")], &["same".into(), "same".into()], &[]).is_none());
    }
}
