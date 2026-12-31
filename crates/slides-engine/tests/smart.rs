//! Diagrams: written as PowerPoint's own, read back, changed and copied.
use slidewell_engine::*;

pub fn diagram(layout: &str, rev: bool) -> El {
    let node = |i: usize, lvl: i64, t: &str| SNode { id: format!("{{0000001{i}-0000-4000-8000-00000000000{i}}}"), lvl: N(lvl), t: t.into(), asst: false };
    let clr = |c: &str| Some(Color { c: c.into(), m: vec![] });
    let nodes = vec![node(1, 0, "Plan"), node(2, 1, "Ask"), node(3, 0, "Build"), node(4, 0, "Ship")];
    let kids = nodes.iter().enumerate().map(|(i, n)| El { kind: "sp".into(), xf: Some(Xf { x: N(i as i64 * 1000000), w: N(900000), h: N(500000), ..Xf::default() }), geom: Some(Geom { name: "roundRect".into(), ..Geom::default() }),
        style: Some(Style { fill: N(1), fillc: clr("accent1"), line: N(2), linec: clr("lt1"), font: Some("minor".into()), fontc: clr("lt1") }), text: Some(Text { paras: vec![Para { runs: vec![Run { t: n.t.clone(), ..Run::default() }], ..Para::default() }], ..Text::default() }), ..El::default() }).collect();
    El { id: N(9), name: "Diagram 8".into(), kind: "smart".into(), xf: Some(Xf { x: N(1000000), y: N(1000000), w: N(8000000), h: N(4500000), ..Xf::default() }), ch: Some(Xf { w: N(8000000), h: N(4500000), ..Xf::default() }),
        smart: Some(Smart { layout: layout.into(), color: "accent1_2".into(), style: "simple1".into(), rev, nodes, ..Smart::default() }), kids, ..El::default() }
}
fn deck(list: Vec<El>) -> (Package, Deck) {
    let mut d: Deck = serde_json::from_str(include_str!("decks/blank.json")).unwrap();
    d.slides[0].els.extend(list);
    let p = write(&blank(), &d).unwrap();
    let d = open(&p).unwrap();
    (p, d)
}
fn smart(d: &Deck, s: usize) -> &El { d.slides[s].els.iter().find(|e| e.kind == "smart").unwrap() }
fn count(p: &Package) -> usize { p.parts.keys().filter(|k| k.starts_with("ppt/diagrams/") && !k.contains("_rels")).count() }

#[test]
fn every_layout_comes_back() {
    for (l, _) in layouts::LAYOUTS {
        let was = diagram(l, l == "process1");
        let (p, d) = deck(vec![was.clone()]);
        let is = smart(&d, 0);
        assert_eq!((is.smart.as_ref(), is.kids.len(), count(&p)), (was.smart.as_ref(), 4, 5), "{l}");
        assert_eq!(is.kids[2].text.as_ref().unwrap().paras[0].runs[0].t, "Build");
        assert_eq!(is.kids[0].style, was.kids[0].style);
        for n in p.parts.keys().filter(|k| k.starts_with("ppt/diagrams/")) { p.xml(n).unwrap().unwrap_or_else(|e| panic!("{l} {n}: {e}")); }
        // Saving again without a change leaves the parts as they are.
        let q = write(&p, &d).unwrap();
        for (n, b) in &p.parts { if n.contains("diagrams") { assert!(q.parts.get(n) == Some(b), "{l} {n}"); } }
    }
}
#[test]
fn words_change_and_the_rest_stays() {
    let (mut p, d) = deck(vec![diagram("default", false)]);
    let n = "ppt/diagrams/data1.xml";
    let x = String::from_utf8(p.parts[n].clone()).unwrap().replace("</dgm:ptLst>", r#"<dgm:pt modelId="7" type="pres"><dgm:prSet custScaleX="150000"/></dgm:pt></dgm:ptLst>"#);
    p.parts.insert(n.into(), x.into_bytes());
    let mut e = open(&p).unwrap();
    let s = e.slides[0].els.iter_mut().find(|e| e.kind == "smart").unwrap().smart.as_mut().unwrap();
    assert!(s.own);
    s.nodes[0].t = "Think\u{b}twice".into();
    let q = write(&p, &e).unwrap();
    assert!(String::from_utf8(q.parts[n].clone()).unwrap().contains("custScaleX"));
    assert_eq!(smart(&open(&q).unwrap(), 0).smart, smart(&e, 0).smart);
    // A new item, another level and another layout.
    let mut e = d.clone();
    let s = e.slides[0].els.iter_mut().find(|e| e.kind == "smart").unwrap().smart.as_mut().unwrap();
    s.nodes.insert(2, SNode { id: "{ABCDEF01-0000-4000-8000-000000000001}".into(), lvl: N(2), t: "Deeper".into(), asst: false });
    s.nodes.remove(0); s.nodes[0].lvl = N(0); s.nodes[1].lvl = N(1);
    (s.layout, s.color, s.style) = ("chevron1".into(), "colorful1".into(), "simple5".into());
    let q = write(&p, &e).unwrap();
    assert_eq!((smart(&open(&q).unwrap(), 0).smart.clone(), count(&q)), (smart(&e, 0).smart.clone(), 5));
    assert!(String::from_utf8(q.parts["ppt/diagrams/layout1.xml"].clone()).unwrap().contains("layout/chevron1"));
}
#[test]
fn copies_have_parts_of_their_own() {
    let (p, mut d) = deck(vec![diagram("process1", false)]);
    let mut s = d.slides[0].clone();
    s.id = "new".into(); s.sid = N(0);
    d.slides.push(s);
    d.slides[1].els.iter_mut().find(|e| e.kind == "smart").unwrap().smart.as_mut().unwrap().nodes[0].t = "Other".into();
    let q = write(&p, &d).unwrap();
    let r = open(&q).unwrap();
    assert_eq!((count(&q), smart(&r, 0).smart.as_ref().unwrap().nodes[0].t.as_str(), smart(&r, 1).smart.as_ref().unwrap().nodes[0].t.as_str(), smart(&r, 1).kids.len()), (10, "Plan", "Other", 4));
    d.slides.truncate(1);
    d.slides[0].els.retain(|e| e.kind != "smart");
    assert_eq!(count(&write(&q, &d).unwrap()), 0);
}
