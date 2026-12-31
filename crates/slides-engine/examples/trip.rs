//! Opens a presentation, makes a small edit on every slide, saves it and lists what the file no longer holds.
//! cargo run -p slidewell-engine --example trip -- in.pptx out.pptx
use slidewell_engine::{open, write, Deck, El, Package, N};
use ooxml::Xml;
use std::{collections::BTreeMap, path::Path};

fn count(x: &Xml, up: &str, out: &mut BTreeMap<String, i64>) {
    *out.entry(format!("{up}/{}", x.name)).or_default() += 1;
    for (k, _) in &x.attrs { if !k.starts_with("xmlns") { *out.entry(format!("{up}/{}@{k}", x.name)).or_default() += 1; } }
    for c in x.elements() { count(c, &x.name, out); }
}
fn edit(l: &mut [El]) {
    for e in l {
        if let Some(r) = e.text.as_mut().and_then(|t| t.paras.iter_mut().flat_map(|p| &mut p.runs).find(|r| r.x.is_none() && r.fld.is_none())) { r.t.push('!'); }
        if let Some(x) = &mut e.xf { x.x.0 += 12700; }
        if e.kind == "group" { edit(&mut e.kids); }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let base = Package::open(Path::new(&a[1])).unwrap();
    let mut d: Deck = open(&base).unwrap();
    for s in &mut d.slides {
        edit(&mut s.els);
        if let Some(t) = &mut s.trans { t.dur.0 += 100; }
        if let Some(a) = s.anims.last_mut() { a.delay = N(a.delay.0 + 100); }
        if let Some(r) = s.notes.as_mut().and_then(|n| n.paras.first_mut()).and_then(|p| p.runs.first_mut()) { r.t.push('!'); }
    }
    let text = serde_json::to_string(&d).unwrap();
    let out = write(&base, &serde_json::from_str(&text).unwrap()).unwrap();
    out.save(Path::new(&a[2])).unwrap();
    for (n, b) in &base.parts {
        let Some(now) = out.parts.get(n) else { println!("gone {n}"); continue };
        if !(n.ends_with(".xml") || n.ends_with(".rels")) { if b != now { println!("changed {n}"); } continue; }
        let (mut was, mut is) = (BTreeMap::new(), BTreeMap::new());
        count(&Xml::parse(b).unwrap(), "", &mut was); count(&Xml::parse(now).unwrap(), "", &mut is);
        for (k, v) in &was { let i = is.get(k).copied().unwrap_or(0); if i < *v { println!("{n}: {k} {v} -> {i}"); } }
    }
    for n in out.parts.keys() { if !base.parts.contains_key(n) { println!("new {n}"); } }
}
