//! Comments and effects that were added here come back as they were, and old ones are kept.
use slidewell_engine::*;

const LINE: &str = "M 0 0 L 0.25 0 E";
fn n(v: i64) -> N { N(v) }
fn deck() -> (Package, Deck) {
    let p = blank();
    let mut d = Deck { w: n(12192000), h: n(6858000), masters: vec![Master { id: "m".into(), theme: Theme { id: "t".into(), name: "Plain".into(), major: "Calibri".into(), minor: "Calibri".into(), ..Theme::default() }, layouts: vec![Layout { id: "l".into(), name: "Blank".into(), t: "blank".into(), ..Layout::default() }], ..Master::default() }], ..Deck::default() };
    let mut s = Slide { id: "new-1".into(), layout: "l".into(), ..Slide::default() };
    s.els = vec![El { id: n(2), name: "Box".into(), kind: "sp".into(), xf: Some(Xf { x: n(0), y: n(0), w: n(900000), h: n(900000), ..Xf::default() }), geom: Some(Geom { name: "rect".into(), ..Geom::default() }), ..El::default() }];
    d.slides = vec![s];
    (p, d)
}
fn part(p: &Package, start: &str) -> Option<String> { p.parts.iter().find(|(k, _)| k.starts_with(start) && k.ends_with(".xml")).map(|(_, v)| String::from_utf8(v.clone()).unwrap()) }

#[test]
fn comments_are_kept_and_answered() {
    let (p, mut d) = deck();
    d.slides[0].comments = vec![Comment { author: "Ana Pop".into(), text: "Bigger title\nplease & thanks".into(), date: "2026-12-30T10:00:00.000".into(), x: n(120000), y: n(50000), ..Comment::default() }];
    let q = write(&p, &d).unwrap();
    let mut e = open(&q).unwrap();
    let c = &e.slides[0].comments[0];
    assert_eq!((c.author.as_str(), c.ini.as_str(), c.text.as_str(), c.x, c.done), ("Ana Pop", "AP", "Bigger title\nplease & thanks", n(120000), false));
    assert!(part(&q, "ppt/authors").is_some() && part(&q, "[Content").unwrap().contains("comments+xml"));
    // Untouched, the part stays byte for byte.
    let name = q.parts.keys().find(|k| k.starts_with("ppt/comments/")).unwrap().clone();
    assert_eq!(write(&q, &e).unwrap().parts[&name], q.parts[&name]);
    let id = c.id.clone();
    let c = &mut e.slides[0].comments[0];
    c.replies.push(Comment { author: "Dan".into(), text: "Done".into(), ..Comment::default() });
    c.done = true;
    let r = write(&q, &e).unwrap();
    let f = open(&r).unwrap();
    let c = &f.slides[0].comments[0];
    assert_eq!((c.id.as_str(), c.done, c.replies.len(), c.replies[0].text.as_str(), c.replies[0].author.as_str()), (id.as_str(), true, 1, "Done", "Dan"));
    assert_eq!(r.parts.keys().filter(|k| k.starts_with("ppt/comments/") && k.ends_with(".xml")).count(), 1);
    // Without comments the part goes.
    let mut g = f.clone();
    g.slides[0].comments.clear();
    assert!(!write(&r, &g).unwrap().parts.keys().any(|k| k.starts_with("ppt/comments/")));
}

#[test]
fn old_comments_are_read_and_changed() {
    let (p, d) = deck();
    let mut q = write(&p, &d).unwrap();
    let slide = q.parts.keys().find(|k| k.starts_with("ppt/slides/slide")).unwrap().clone();
    let ns = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
    q.parts.insert("ppt/commentAuthors.xml".into(), format!(r#"<p:cmAuthorLst {ns}><p:cmAuthor id="1" name="Old Hand" initials="OH" lastIdx="1" clrIdx="0"/></p:cmAuthorLst>"#).into_bytes());
    q.parts.insert("ppt/comments/comment1.xml".into(), format!(r#"<p:cmLst {ns}><p:cm authorId="1" dt="2013-01-01T00:00:00.000" idx="1"><p:pos x="10" y="20"/><p:text>First</p:text></p:cm><p:cm authorId="1" dt="2013-01-02T00:00:00.000" idx="2"><p:pos x="10" y="20"/><p:text>Answer</p:text><p:extLst><p:ext uri="{{C676402C-5697-4E1C-873F-D02D1690AC5C}}"><p15:threadingInfo xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main"><p15:parentCm authorId="1" idx="1"/></p15:threadingInfo></p:ext></p:extLst></p:cm></p:cmLst>"#).into_bytes());
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    q.add_rel("ppt/presentation.xml", &format!("{rel}/commentAuthors"), "ppt/commentAuthors.xml", false);
    q.add_rel(&slide, &format!("{rel}/comments"), "ppt/comments/comment1.xml", false);
    let mut e = open(&q).unwrap();
    let c = &e.slides[0].comments;
    assert_eq!((c.len(), c[0].author.as_str(), c[0].text.as_str(), c[0].x, c[0].replies[0].text.as_str()), (1, "Old Hand", "First", n(15875), "Answer"));
    assert!(write(&q, &e).unwrap().parts.contains_key("ppt/comments/comment1.xml"));
    e.slides[0].comments[0].text = "Changed".into();
    let r = write(&q, &e).unwrap();
    assert!(!r.parts.contains_key("ppt/comments/comment1.xml") && !r.parts.contains_key("ppt/commentAuthors.xml"));
    let c = &open(&r).unwrap().slides[0].comments;
    assert_eq!((c[0].text.as_str(), c[0].author.as_str(), c[0].replies[0].text.as_str()), ("Changed", "Old Hand", "Answer"));
}

#[test]
fn every_effect_comes_back() {
    let (p, mut d) = deck();
    let make = |cls: &str, fx: &str, dir: Option<&str>, dur: i64, path: Option<&str>| Anim { el: n(2), cls: cls.into(), fx: fx.into(), dir: dir.map(Into::into), on: "click".into(), dur: n(dur), path: path.map(Into::into), ..Anim::default() };
    let mut all = vec![];
    for fx in ["blinds", "circle", "split", "wheel", "turn", "float"] { for c in ["entr", "exit"] { all.push(make(c, fx, None, 700, None)); } }
    all.push(make("emph", "clear", None, 0, None)); all.push(make("emph", "teeter", None, 1000, None)); all.push(make("emph", "blink", None, 500, None));
    for w in ["u", "d", "l", "r"] { all.push(make("path", "line", Some(w), 2000, Some(LINE))); }
    all.push(make("path", "circle", None, 2000, Some("M 0 0 C 0.1 0 0.1 0.1 0 0.1 Z E"))); all.push(make("path", "draw", None, 1500, Some("M 0 0 L 0.1 0.2 E")));
    for fx in ["randombar", "bounce", "swivel", "dissolve", "checker", "wedge", "box", "diamond", "plus"] { for c in ["entr", "exit"] { all.push(make(c, fx, None, 700, None)); } }
    for (fx, dir) in [("peek", "l"), ("peek", "d"), ("fly", "ru"), ("blinds", "v"), ("randombar", "v"), ("checker", "v"), ("split", "hin"), ("wheel", "4"), ("circle", "in"), ("float", "d")] { for c in ["entr", "exit"] { all.push(make(c, fx, Some(dir), 600, None)); } }
    for fx in ["darken", "lighten", "desaturate", "complement", "pulse", "fontcolor", "objcolor", "colorpulse"] { all.push(make("emph", fx, None, 900, None)); }
    all.push(Anim { amt: Some(n(400)), ..make("emph", "grow", None, 900, None) }); all.push(Anim { amt: Some(n(-90)), ..make("emph", "spin", None, 900, None) });
    for (fx, w) in [("line", "rd"), ("arc", "u"), ("arc", "l"), ("turn", "ru")] { all.push(make("path", fx, Some(w), 2000, Some(LINE))); }
    for fx in ["star", "heart", "wave", "zigzag", "triangle", "diamond"] { all.push(make("path", fx, None, 2000, Some(LINE))); }
    for a in &mut all { if matches!(a.fx.as_str(), "fontcolor" | "objcolor") { a.c = Some(Color { c: "accent2".into(), m: vec![] }); } if a.fx == "colorpulse" { a.c = Some(Color { c: "#ff0000".into(), m: vec![] }); } }
    d.slides[0].anims = all.clone();
    // PowerPoint drops an effect that shares its number with another one on the same shape.
    let x = part(&write(&p, &d).unwrap(), "ppt/slides/slide").unwrap();
    for i in 0..all.len() { assert_eq!(x.matches(&format!("grpId=\"{i}\"")).count(), 2, "{i}"); }
    for (kind, dir) in [("pull", Some("l")), ("split", Some("out")), ("circle", None), ("wheel", None), ("blinds", Some("horz")), ("cut", None), ("cut", Some("black")), ("fade", Some("black")), ("split", Some("hin")), ("wheel", Some("8")), ("cover", Some("ru")), ("randomBar", Some("vert")), ("dissolve", None), ("checker", Some("vert")), ("comb", None), ("diamond", None), ("plus", None), ("wedge", None), ("random", None),
        ("morph", None), ("morph", Some("byWord")), ("reveal", Some("r")), ("flash", None), ("doors", Some("vert")), ("window", None), ("flip", Some("l")), ("prism", Some("u")), ("gallery", Some("l")), ("conveyor", Some("r")), ("pan", Some("d")), ("flythrough", Some("out")), ("ferris", Some("l")), ("fallOver", None), ("pageCurlDouble", Some("r"))] {
        d.slides[0].trans = Some(Trans { kind: kind.into(), dir: dir.map(Into::into), dur: n(800), ..Trans::default() });
        let e = open(&write(&p, &d).unwrap()).unwrap();
        assert_eq!(e.slides[0].trans, d.slides[0].trans);
        let back: Vec<Anim> = e.slides[0].anims.iter().map(|a| Anim { raw: None, ..a.clone() }).collect();
        assert_eq!(back.len(), all.len());
        for (a, b) in back.iter().zip(&all) { assert_eq!(a, b); }
    }
}
/// Settings the program does not know stay with the transition.
#[test]
fn an_unknown_transition_is_left_alone() {
    let (p, mut d) = deck();
    d.slides[0].trans = Some(Trans { kind: "prism".into(), dir: Some("u".into()), dur: n(800), ..Trans::default() });
    let mut z = write(&p, &d).unwrap();
    let name = z.parts.iter().find(|(k, v)| k.starts_with("ppt/slides/slide") && String::from_utf8_lossy(v).contains("p14:prism")).unwrap().0.to_string();
    let x = String::from_utf8(z.parts[&name].to_vec()).unwrap().replace("<p14:prism ", "<p14:prism isContent=\"1\" ");
    z.parts.insert(name, x.into_bytes());
    let mut e = open(&z).unwrap();
    assert_eq!(e.slides[0].trans.as_ref().unwrap().kind, "other");
    e.slides[0].hidden = true;
    assert!(part(&write(&z, &e).unwrap(), "ppt/slides/slide").unwrap().contains("isContent=\"1\""));
}
