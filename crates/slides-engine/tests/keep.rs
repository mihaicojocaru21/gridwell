//! Small changes leave what surrounds them alone.
use slidewell_engine::*;

fn deck(slide: &str) -> (Package, Deck) {
    let d: Deck = serde_json::from_str(include_str!("decks/blank.json")).unwrap();
    let mut p = write(&blank(), &d).unwrap();
    let part = open(&p).unwrap().slides[0].id.clone();
    p.parts.insert("ppt/media/audio1.wav".into(), b"RIFF".to_vec());
    p.set_default_type("wav", "audio/wav");
    p.add_rel(&part, "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio", "ppt/media/audio1.wav", false);
    let id = p.rels(&part).into_iter().find(|r| r.kind.ends_with("/audio")).unwrap().id;
    let ns = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;
    p.parts.insert(part, format!("<p:sld {ns}>{}</p:sld>", slide.replace("SND", &id)).into_bytes());
    let d = open(&p).unwrap();
    (p, d)
}
fn slide(p: &Package, d: &Deck) -> String { let o = write(p, d).unwrap(); String::from_utf8(o.parts[&d.slides[0].id].clone()).unwrap() }
const HEAD: &str = r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;

#[test]
fn transition_sounds_stay() {
    let (p, mut d) = deck(&format!(r#"{HEAD}</p:spTree></p:cSld><mc:AlternateContent><mc:Choice Requires="p14"><p:transition spd="slow" p14:dur="2000"><p14:reveal/><p:sndAc><p:stSnd><p:snd r:embed="SND" name="a.wav"/></p:stSnd></p:sndAc></p:transition></mc:Choice><mc:Fallback><p:transition spd="slow"><p:fade/><p:sndAc><p:stSnd><p:snd r:embed="SND" name="a.wav"/></p:stSnd></p:sndAc></p:transition></mc:Fallback></mc:AlternateContent>"#));
    d.slides[0].trans.as_mut().unwrap().dur = N(1500);
    d.slides[0].trans.as_mut().unwrap().after = Some(N(3000));
    let x = slide(&p, &d);
    assert_eq!((x.matches("p:stSnd>").count(), x.matches("p14:reveal").count(), x.matches("p:fade").count(), x.matches("advTm=\"3000\"").count()), (4, 1, 1, 2), "{x}");
    assert!(x.contains("p14:dur=\"1500\""));
    let t = d.slides[0].trans.as_mut().unwrap();
    (t.kind, t.dir) = ("push".into(), Some("l".into()));
    assert_eq!(slide(&p, &d).matches("<p:stSnd>").count(), 2);
}
#[test]
fn chart_builds_stay() {
    let fx = |n: i64, id: i64, sp: &str, grp: &str| format!(r#"<p:par><p:cTn id="{n}" presetID="{id}" presetClass="entr" presetSubtype="0" fill="hold" {grp} nodeType="clickEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="9{n}" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="{sp}"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par>"#);
    let sp = |id: i64| format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="S{id}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#);
    let frame = r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="C"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="9" cy="9"/></p:xfrm><a:graphic><a:graphicData uri="x"/></a:graphic></p:graphicFrame>"#;
    let (p, mut d) = deck(&format!(r#"{HEAD}{}{frame}</p:spTree></p:cSld><p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{}{}</p:childTnLst></p:cTn></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst><p:bldLst><p:bldP spid="3" grpId="0" animBg="1" advAuto="5"/><p:bldGraphic spid="4" grpId="0"><p:bldSub><a:bldChart bld="series"/></p:bldSub></p:bldGraphic></p:bldLst></p:timing>"#, sp(3), fx(3, 1, "3", r#"grpId="0""#), fx(4, 1, "4", r#"grpId="0""#)));
    assert_eq!(d.slides[0].anims.len(), 2);
    d.slides[0].anims[1].delay = N(500);
    let x = slide(&p, &d);
    assert!(x.contains("bld=\"series\"") && x.contains("advAuto=\"5\"") && x.matches("grpId=\"0\"").count() == 4, "{x}");
}
#[test]
fn outlines_can_be_edited() {
    let (p, mut d) = deck(&format!(r#"{HEAD}<p:sp><p:nvSpPr><p:cNvPr id="2" name="F"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst><a:gd name="q" fmla="*/ w 1 2"/></a:gdLst><a:ahLst/><a:cxnLst/><a:rect l="0" t="0" r="r" b="b"/><a:pathLst><a:path><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:lnTo><a:pt x="q" y="b"/></a:lnTo><a:close/></a:path></a:pathLst></a:custGeom></p:spPr></p:sp></p:spTree></p:cSld>"#));
    d.slides[0].els[0].xf.as_mut().unwrap().x = N(5);
    assert!(slide(&p, &d).contains("*/ w 1 2"));
    d.slides[0].els[0].geom.as_mut().unwrap().paths[0].d = "M0 0 L70 100 Z".into();
    let x = slide(&p, &d);
    assert!(x.contains(r#"<a:pt x="70" y="100"/>"#) && !x.contains("*/ w 1 2"), "{x}");
}
const EQ: &str = r#"<a14:m><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:sSup><m:e><m:r><a:rPr lang="en-GB" i="1"/><m:t>x</m:t></m:r></m:e><m:sup><m:r><a:rPr lang="en-GB" i="1"/><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></m:oMathPara></a14:m>"#;
#[test]
fn equations_stay_and_can_be_changed() {
    let sp = |body: &str| format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="E"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{body}"#);
    let (p, mut d) = deck(&format!(r#"{HEAD}<mc:AlternateContent><mc:Choice xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="a14">{}</p:spPr><p:txBody><a:bodyPr/><a:p>{EQ}</a:p></p:txBody></p:sp></mc:Choice><mc:Fallback>{}<a:blipFill><a:blip r:embed="SND"/></a:blipFill></p:spPr></p:sp></mc:Fallback></mc:AlternateContent></p:spTree></p:cSld>"#, sp(""), sp("")));
    let x = slide(&p, &d);
    assert!(x.contains(EQ) && x.contains("a:blipFill"), "{x}");
    let e = &mut d.slides[0].els[0];
    assert_eq!((e.kind.as_str(), e.id), ("sp", N(2)));
    e.xf.as_mut().unwrap().x = N(7);
    let x = slide(&p, &d);
    assert!(x.matches(r#"<a:off x="7""#).count() == 2 && x.contains("a:blipFill"), "{x}");
    let r = &mut d.slides[0].els[0].text.as_mut().unwrap().paras[0].runs[0];
    (r.p.sz, r.t) = (Some(N(4000)), "x^2".into());
    let x = slide(&p, &d);
    assert!(x.matches(r#"sz="4000""#).count() == 2 && x.contains("<a:t>x^2</a:t>") && !x.contains("a:blipFill"), "{x}");
    let again = open(&write(&p, &d).unwrap()).unwrap();
    assert_eq!(again.slides[0].els[0].text.as_ref().unwrap().paras[0].runs[0].p.sz, Some(N(4000)));
    d.slides[0].els[0].text.as_mut().unwrap().paras[0].runs.clear();
    assert!(!slide(&p, &d).contains("AlternateContent"));
}
#[test]
fn a_new_equation_is_written_for_both() {
    let (p, mut d) = deck(&format!("{HEAD}</p:spTree></p:cSld>"));
    let run = Run { t: "x^2".into(), x: Some(EQ.into()), ..Run::default() };
    let text = Text { paras: vec![Para { runs: vec![run], ..Para::default() }], ..Text::default() };
    d.slides[0].els.push(El { id: N(2), name: "E".into(), kind: "sp".into(), tb: true, text: Some(text), ..El::default() });
    let x = slide(&p, &d);
    assert!(x.contains(r#"Requires="a14""#) && x.contains("<a:t>x^2</a:t>"), "{x}");
    assert!(open(&write(&p, &d).unwrap()).unwrap().slides[0].els[0].text.as_ref().unwrap().paras[0].runs[0].x.is_some());
}
#[test]
fn shows_and_their_settings_come_back() {
    let (p, mut d) = deck(&format!("{HEAD}</p:spTree></p:cSld>"));
    let mut extra = d.slides[0].clone();
    extra.id = "new".into();
    extra.sid = N(0);
    d.slides.push(extra);
    d.customs = vec![Custom { id: N(0), name: "Short & sweet".into(), slides: vec!["new".into(), d.slides[0].id.clone(), "new".into()] }];
    d.loopshow = true;
    d.setup = Setup { kind: Some("kiosk".into()), noanim: true, notimes: true, custom: Some(N(0)), ..Setup::default() };
    let q = write(&p, &d).unwrap();
    let mut a = open(&q).unwrap();
    assert_eq!((a.loopshow, &a.setup, a.customs[0].name.as_str()), (true, &d.setup, "Short & sweet"));
    assert_eq!(a.customs[0].slides, [1, 0, 1].map(|i: usize| a.slides[i].id.clone()));
    a.setup = Setup { from: Some(N(1)), to: Some(N(2)), ..Setup::default() };
    a.slides.pop();
    let b = open(&write(&q, &a).unwrap()).unwrap();
    assert_eq!((&b.setup, b.customs[0].slides.len()), (&a.setup, 1));
}

#[test]
fn looks_come_back() {
    let (p, mut d) = deck(&format!("{HEAD}</p:spTree></p:cSld>"));
    let c = |c: &str| Color { c: c.into(), m: vec![("alpha".into(), N(40000))] };
    let sp = |id: i64| El { id: N(id), name: "S".into(), kind: "sp".into(), xf: Some(Xf { x: N(1), y: N(2), w: N(900000), h: N(900000), ..Xf::default() }), geom: Some(Geom { name: "rect".into(), ..Geom::default() }), ..El::default() };
    let mut a = El { glow: Some(Glow { c: c("accent2"), r: N(101600) }), soft: Some(N(63500)), reflect: Some(Reflect { a: N(52000), end: N(35000), dist: N(50800), blur: N(6350) }), shadow: Some(Shadow { c: c("#000000"), blur: N(9), dist: N(8), dir: N(7), inner: false }), ..sp(2) };
    a.geom = Some(Geom { name: "custom".into(), paths: vec![GPath { w: N(900000), h: N(900000), d: "M0 0 L900000 0 C900000 500000 500000 900000 0 900000 Z".into(), ..GPath::default() }], ..Geom::default() });
    d.slides[0].els = vec![a, El { kind: "pic".into(), pic: Some(Pic { media: Some("ppt/media/audio1.wav".into()), clear: Some(Color { c: "#ffffff".into(), m: vec![] }), duo: vec![Color { c: "#000000".into(), m: vec![] }, Color { c: "accent1".into(), m: vec![("tint".into(), N(45000))] }], ..Pic::default() }), ..sp(3) }];
    let q = write(&p, &d).unwrap();
    let mut b = open(&q).unwrap();
    for (x, y) in b.slides[0].els.iter().zip(&d.slides[0].els) {
        assert_eq!((&x.glow, &x.soft, &x.reflect, &x.shadow), (&y.glow, &y.soft, &y.reflect, &y.shadow));
        if let (Some(x), Some(y)) = (&x.pic, &y.pic) { assert_eq!((&x.clear, &x.duo), (&y.clear, &y.duo)); }
    }
    let x = String::from_utf8(q.parts[&b.slides[0].id].clone()).unwrap();
    let at = |s: &str| x.find(s).unwrap();
    assert!(at("<a:glow") < at("<a:outerShdw") && at("<a:outerShdw") < at("<a:reflection") && at("<a:reflection") < at("<a:softEdge"));
    for e in &mut b.slides[0].els { (e.glow, e.soft, e.reflect) = (None, None, None); if let Some(p) = &mut e.pic { (p.clear, p.duo) = (None, vec![]); } }
    let x = slide(&q, &b);
    assert!(!x.contains("a:glow") && !x.contains("a:reflection") && !x.contains("a:clrChange") && !x.contains("a:duotone") && x.contains("a:outerShdw"));
}

#[test]
fn cell_text_direction_and_margins_come_back() {
    let (p, mut d) = deck(&format!("{HEAD}</p:spTree></p:cSld>"));
    let c = Cell { vert: Some("vert270".into()), ml: Some(N(0)), mt: Some(N(190500)), ..Cell::default() };
    d.slides[0].els = vec![El { id: N(2), name: "T".into(), kind: "table".into(), xf: Some(Xf { w: N(900000), h: N(400000), ..Xf::default() }), table: Some(Table { cols: vec![N(900000)], rows: vec![Row { h: N(400000), cells: vec![c], ..Row::default() }], ..Table::default() }), ..El::default() }];
    let q = write(&p, &d).unwrap();
    let mut b = open(&q).unwrap();
    let cell = &mut b.slides[0].els[0].table.as_mut().unwrap().rows[0].cells[0];
    assert_eq!((cell.vert.as_deref(), cell.ml, cell.mt), (Some("vert270"), Some(N(0)), Some(N(190500))));
    cell.vert = None;
    assert!(!slide(&q, &b).contains("vert270"));
}
