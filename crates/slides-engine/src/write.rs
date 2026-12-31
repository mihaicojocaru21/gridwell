//! Model to .pptx: starts from the XML each piece was read from and changes what differs.
use crate::{chart, comments, layouts, model::*, read::{self, from_str, main_part, to_str, token, untoken, FILLS}, smart, timing, NS_A, NS_A14, NS_MC, NS_P, NS_P14, NS_R, REL};
use ooxml::{Node, Package, Rel, Xml};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Display;

fn e(n: &str) -> Xml { Xml::new(n) }
fn opt<T: Display + PartialEq>(x: &mut Xml, k: &str, old: &Option<T>, new: &Option<T>) { if old != new { match new { Some(v) => x.set(k, &v.to_string()), None => x.unset(k) } } }
fn optb(x: &mut Xml, k: &str, old: &Option<bool>, new: &Option<bool>) { opt(x, k, &old.map(u8::from), &new.map(u8::from)); }
fn set_flag(x: &mut Xml, k: &str, old: bool, new: bool) { if old != new { if new { x.set(k, "1") } else { x.unset(k) } } }
/// Replaces the children named in `slot` by `new`, at the place the schema gives them in `order`.
pub fn put(x: &mut Xml, slot: &[&str], new: Option<Xml>, order: &[&str]) {
    x.children.retain(|c| !matches!(c, Node::Element(e) if slot.contains(&e.name.as_str())));
    let Some(n) = new else { return };
    let last = order.iter().rposition(|o| slot.contains(o)).unwrap_or(order.len());
    let at = x.children.iter().position(|c| matches!(c, Node::Element(e) if order.iter().position(|o| *o == e.name).is_some_and(|p| p > last))).unwrap_or(x.children.len());
    x.children.insert(at, Node::Element(n));
}
fn child_mut<'a>(x: &'a mut Xml, n: &str, order: &[&str]) -> &'a mut Xml {
    if x.get(n).is_none() { put(x, &[n], Some(e(n)), order); }
    let i = x.children.iter().position(|c| matches!(c, Node::Element(e) if e.name == n)).unwrap_or(0);
    match &mut x.children[i] { Node::Element(e) => e, Node::Text(_) => unreachable!() }
}

pub fn color(c: &Color) -> Xml {
    let mut x = match c.c.strip_prefix('#') { Some(h) => e("a:srgbClr").with("val", &h.to_uppercase()), None => e("a:schemeClr").with("val", &c.c) };
    for (k, v) in &c.m { x.push(e(&format!("a:{k}")).with("val", &v.to_string())); }
    x
}
fn solid(c: &Color) -> Xml { e("a:solidFill").child(color(c)) }
fn media_token(m: &str) -> String { token(&Rel { id: String::new(), kind: format!("{REL}image"), target: m.into(), external: false }) }
pub fn fill(f: &Fill) -> Xml {
    let grey = Color { c: "bg1".into(), m: vec![] };
    match f.t.as_str() {
        "solid" => solid(f.c.as_ref().unwrap_or(&grey)),
        "grad" => {
            let mut l = e("a:gsLst");
            for s in &f.stops { l.push(e("a:gs").with("pos", &s.p.to_string()).child(color(&s.c))); }
            let x = e("a:gradFill").with("rotWithShape", "1").child(l);
            match &f.path { Some(p) => x.child(e("a:path").with("path", p).child(e("a:fillToRect").with("l", "50000").with("t", "50000").with("r", "50000").with("b", "50000"))), None => x.child(e("a:lin").with("ang", &f.ang.unwrap_or_default().to_string()).with("scaled", "0")) }
        }
        "pic" => {
            let mut b = e("a:blip").with("r:embed", &media_token(f.media.as_deref().unwrap_or("")));
            if let Some(a) = f.alpha { b.push(e("a:alphaModFix").with("amt", &a.to_string())); }
            e("a:blipFill").with("rotWithShape", "1").child(b).child(e("a:srcRect")).child(if f.tile { e("a:tile").with("tx", "0").with("ty", "0").with("sx", "100000").with("sy", "100000").with("flip", "none").with("algn", "tl") } else { e("a:stretch").child(e("a:fillRect")) })
        }
        "patt" => e("a:pattFill").with("prst", f.patt.as_deref().unwrap_or("pct20")).child(e("a:fgClr").child(color(f.c.as_ref().unwrap_or(&grey)))).child(e("a:bgClr").child(color(f.bg.as_ref().unwrap_or(&grey)))),
        "group" => e("a:grpFill"),
        _ => e("a:noFill"),
    }
}
const LN: [&str; 14] = ["a:noFill", "a:solidFill", "a:gradFill", "a:pattFill", "a:prstDash", "a:custDash", "a:round", "a:bevel", "a:miter", "a:headEnd", "a:tailEnd", "a:extLst", "", ""];
fn line_xml(raw: Option<&Xml>, l: &Line, tag: &str) -> Xml {
    let mut x = raw.cloned().unwrap_or_else(|| e(tag));
    let old = read::line(&x);
    opt(&mut x, "w", &old.w, &l.w);
    if old.fill != l.fill { put(&mut x, &FILLS, l.fill.as_ref().map(fill), &LN); }
    if old.dash != l.dash { put(&mut x, &["a:prstDash", "a:custDash"], l.dash.as_ref().map(|d| e("a:prstDash").with("val", d)), &LN); }
    let end = |n: &str, v: &End| { let mut x = e(n).with("type", &v.t); if let Some(w) = &v.w { x.set("w", w); } if let Some(l) = &v.l { x.set("len", l); } x };
    if old.head != l.head { put(&mut x, &["a:headEnd"], l.head.as_ref().map(|v| end("a:headEnd", v)), &LN); }
    if old.tail != l.tail { put(&mut x, &["a:tailEnd"], l.tail.as_ref().map(|v| end("a:tailEnd", v)), &LN); }
    x
}
fn link_xml(tag: &str, l: &Link) -> Xml {
    let rel = |kind: &str, external| token(&Rel { id: String::new(), kind: format!("{REL}{kind}"), target: l.to.clone(), external });
    let jump = |j: &str| e(tag).with("r:id", "").with("action", &format!("ppaction://hlinkshowjump?jump={j}"));
    let mut x = match l.kind.as_str() {
        "slide" => e(tag).with("r:id", &rel("slide", false)).with("action", "ppaction://hlinksldjump"),
        "next" => jump("nextslide"), "prev" => jump("previousslide"), "first" => jump("firstslide"), "last" => jump("lastslide"), "end" => jump("endshow"),
        _ => e(tag).with("r:id", &rel("hyperlink", true)),
    };
    if let Some(t) = &l.tip { x.set("tooltip", t); }
    x
}

const RPR: [&str; 19] = ["a:ln", "a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill", "a:effectLst", "a:effectDag", "a:highlight", "a:uLnTx", "a:uLn", "a:latin", "a:ea", "a:cs", "a:sym", "a:hlinkClick", "a:hlinkMouseOver", "a:extLst"];
pub fn rprops(p: &RProps, tag: &str) -> Xml {
    let mut x = p.raw.as_deref().and_then(from_str).unwrap_or_else(|| e(tag));
    x.name = tag.into();
    let o = read::rprops_bare(&x);
    opt(&mut x, "sz", &o.sz, &p.sz); optb(&mut x, "b", &o.b, &p.b); optb(&mut x, "i", &o.i, &p.i); opt(&mut x, "u", &o.u, &p.u); opt(&mut x, "strike", &o.s, &p.s);
    opt(&mut x, "cap", &o.cap, &p.cap); opt(&mut x, "spc", &o.spc, &p.spc); opt(&mut x, "baseline", &o.base, &p.base);
    if o.fill != p.fill { put(&mut x, &FILLS, p.fill.as_ref().map(fill), &RPR); }
    if o.hl != p.hl { put(&mut x, &["a:highlight"], p.hl.as_ref().map(|c| e("a:highlight").child(color(c))), &RPR); }
    if o.font != p.font {
        put(&mut x, &["a:latin"], p.font.as_ref().map(|f| e("a:latin").with("typeface", f)), &RPR);
        // Without this, scripts other than Latin would stay in the old font.
        put(&mut x, &["a:cs"], p.font.as_ref().filter(|f| !f.starts_with('+')).map(|f| e("a:cs").with("typeface", f)), &RPR);
    }
    if o.link != p.link { put(&mut x, &["a:hlinkClick"], p.link.as_ref().map(|l| link_xml("a:hlinkClick", l)), &RPR); }
    x
}
const PPR: [&str; 17] = ["a:lnSpc", "a:spcBef", "a:spcAft", "a:buClrTx", "a:buClr", "a:buSzTx", "a:buSzPct", "a:buSzPts", "a:buFontTx", "a:buFont", "a:buNone", "a:buAutoNum", "a:buChar", "a:buBlip", "a:tabLst", "a:defRPr", "a:extLst"];
pub fn pprops(p: &PProps, tag: &str) -> Xml {
    let mut x = p.raw.as_deref().and_then(from_str).unwrap_or_else(|| e(tag));
    x.name = tag.into();
    let o = read::pprops_bare(&x);
    opt(&mut x, "marL", &o.ml, &p.ml);
    if o.lvl != p.lvl { if p.lvl.0 == 0 { x.unset("lvl") } else { x.set("lvl", &p.lvl.0.clamp(0, 8).to_string()) } }
    opt(&mut x, "indent", &o.ind, &p.ind); opt(&mut x, "algn", &o.al, &p.al); optb(&mut x, "rtl", &o.rtl, &p.rtl);
    let spc = |n: &str, s: &Spc| e(n).child(match (s.pct, s.pts) { (_, Some(v)) => e("a:spcPts").with("val", &v.to_string()), (v, _) => e("a:spcPct").with("val", &v.unwrap_or(N(100000)).to_string()) });
    for (n, a, b) in [("a:lnSpc", &o.ls, &p.ls), ("a:spcBef", &o.sb, &p.sb), ("a:spcAft", &o.sa, &p.sa)] { if a != b { put(&mut x, &[n], b.as_ref().map(|s| spc(n, s)), &PPR); } }
    if o.bu != p.bu {
        let b = p.bu.clone().unwrap_or_default();
        put(&mut x, &["a:buClrTx", "a:buClr"], b.c.as_ref().map(|c| e("a:buClr").child(color(c))), &PPR);
        put(&mut x, &["a:buSzTx", "a:buSzPct", "a:buSzPts"], b.sz.map(|s| e("a:buSzPct").with("val", &s.to_string())), &PPR);
        put(&mut x, &["a:buFontTx", "a:buFont"], b.font.as_ref().map(|f| e("a:buFont").with("typeface", f)), &PPR);
        let new = match b.t.as_str() {
            "none" => Some(e("a:buNone")), "char" => Some(e("a:buChar").with("char", b.ch.as_deref().unwrap_or("•"))),
            "auto" => { let mut n = e("a:buAutoNum").with("type", b.num.as_deref().unwrap_or("arabicPeriod")); if let Some(s) = b.start { n.set("startAt", &s.to_string()); } Some(n) }
            _ => None,
        };
        put(&mut x, &["a:buNone", "a:buAutoNum", "a:buChar", "a:buBlip"], new, &PPR);
    }
    let d = x.get("a:defRPr").cloned();
    let new = p.def.as_ref().map(|d| rprops(d, "a:defRPr"));
    if d != new { put(&mut x, &["a:defRPr"], new, &PPR); }
    x
}
fn levels(v: &[PProps], tag: &str) -> Xml {
    let mut x = e(tag);
    for (i, p) in v.iter().enumerate() { if *p != PProps::default() { let mut p = p.clone(); p.lvl = N(0); x.push(pprops(&p, &format!("a:lvl{}pPr", i + 1))); } }
    x
}
/// Gives every piece of an equation the size, weight and colour of its run.
fn repaint(x: &mut Xml, p: &RProps) {
    if x.name == "a:rPr" { *x = rprops(&RProps { sz: p.sz, b: p.b, fill: p.fill.clone(), ..read::rprops(x) }, "a:rPr"); return; }
    for c in x.elements_mut() { repaint(c, p); }
}
/// Equations need a version for programs that do not know them: the same shape with the equation as a line of text.
fn with_fallback(x: Xml, was: Option<Xml>, old: &El, n: &El) -> Xml {
    if read::find(&x, "a14:m").is_none() { return x; }
    if let Some(mut w) = was.filter(|_| old.text == n.text && old.table == n.table) {
        if let Some(f) = w.get_mut("mc:Fallback") {
            if let (true, Some(t)) = (old.xf != n.xf, &n.xf) { for c in f.elements_mut() { move_all(c, t); } }
            renumber(f, old.id, n.id);
        }
        if let Some(c) = w.get_mut("mc:Choice") { for s in c.elements_mut().filter(|e| read::is_shape(&e.name)) { *s = x.clone(); } }
        return w;
    }
    fn plain(x: &mut Xml, t: &mut dyn Iterator<Item = &str>) { for c in x.elements_mut() { if c.name == "a14:m" { *c = e("a:r").child(e("a:rPr").with("lang", "en-US")).child(e("a:t").text(t.next().unwrap_or(""))); } else { plain(c, t); } } }
    let runs = |t: &Text| t.paras.iter().flat_map(|p| &p.runs).filter(|r| r.x.as_deref().is_some_and(|x| x.contains("a14:m"))).map(|r| r.t.clone()).collect::<Vec<_>>();
    let words: Vec<String> = n.text.iter().flat_map(&runs).chain(n.table.iter().flat_map(|t| &t.rows).flat_map(|r| &r.cells).flat_map(|c| runs(&c.text))).collect();
    let mut f = x.clone();
    plain(&mut f, &mut words.iter().map(String::as_str));
    e("mc:AlternateContent").with("xmlns:mc", NS_MC).child(e("mc:Choice").with("xmlns:a14", NS_A14).with("Requires", "a14").child(x)).child(e("mc:Fallback").child(f))
}
fn para(p: &Para) -> Xml {
    let mut x = e("a:p");
    if p.p != PProps::default() { x.push(pprops(&p.p, "a:pPr")); }
    for r in &p.runs {
        if let Some(mut raw) = r.x.as_deref().and_then(from_str) { if read::find(&raw, "a:rPr").map(read::rprops).is_some_and(|o| (&o.sz, &o.b, &o.fill) != (&r.p.sz, &r.p.b, &r.p.fill)) { repaint(&mut raw, &r.p); } x.push(raw); continue; }
        let rp = rprops(&r.p, "a:rPr");
        if let Some(f) = &r.fld {
            x.push(e("a:fld").with("id", if f == "slidenum" { "{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" } else { "{5BCAD085-E8A6-8845-BD4E-CB4CCA059FC4}" }).with("type", f).child(rp).child(e("a:t").text(&r.t)));
            continue;
        }
        for (i, t) in r.t.split('\u{b}').enumerate() {
            if i > 0 { x.push(e("a:br").child(rp.clone())); }
            if !t.is_empty() { x.push(e("a:r").child(rp.clone()).child(e("a:t").text(t))); }
        }
    }
    if let Some(r) = &p.end { x.push(rprops(r, "a:endParaRPr")); }
    x
}
const BODY: [&str; 8] = ["a:prstTxWarp", "a:noAutofit", "a:normAutofit", "a:spAutoFit", "a:scene3d", "a:sp3d", "a:flatTx", "a:extLst"];
/// Brings a text body in line with the model. `x` may be new.
fn text_body(x: &mut Xml, t: &Text) {
    let order = ["a:bodyPr", "a:lstStyle", "a:p"];
    let old = read::text_body(x);
    let b = child_mut(x, "a:bodyPr", &order);
    let (o, n) = (&old.body, &t.body);
    if o != n {
        opt(b, "vert", &o.vert, &n.vert); opt(b, "wrap", &o.wrap, &n.wrap); opt(b, "lIns", &o.l, &n.l); opt(b, "tIns", &o.t, &n.t); opt(b, "rIns", &o.r, &n.r); opt(b, "bIns", &o.b, &n.b);
        opt(b, "numCol", &o.cols, &n.cols); opt(b, "anchor", &o.anchor, &n.anchor); optb(b, "anchorCtr", &o.ctr, &n.ctr);
        if (&o.fit, o.scale, o.red) != (&n.fit, n.scale, n.red) {
            let f = n.fit.as_deref().map(|f| match f { "shrink" => { let mut a = e("a:normAutofit"); if let Some(s) = n.scale { a.set("fontScale", &s.to_string()); } if let Some(s) = n.red { a.set("lnSpcReduction", &s.to_string()); } a } "shape" => e("a:spAutoFit"), _ => e("a:noAutofit") });
            put(b, &["a:noAutofit", "a:normAutofit", "a:spAutoFit"], f, &BODY);
        }
    }
    if old.lst != t.lst { put(x, &["a:lstStyle"], Some(levels(&t.lst, "a:lstStyle")), &order); }
    child_mut(x, "a:lstStyle", &order);
    if old.paras != t.paras || t.paras.is_empty() { x.remove("a:p"); for p in &t.paras { x.push(para(p)); } if t.paras.is_empty() { x.push(e("a:p")); } }
}

const SPPR: [&str; 13] = ["a:xfrm", "a:custGeom", "a:prstGeom", "a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill", "a:ln", "a:effectLst", "a:effectDag", "a:scene3d"];
fn set_xf(x: &mut Xml, t: &Xf, ch: Option<&Xf>) {
    let order = ["a:off", "a:ext", "a:chOff", "a:chExt"];
    for (k, on) in [("flipH", t.fh), ("flipV", t.fv)] { if on { x.set(k, "1") } else { x.unset(k) } }
    if t.rot.0 == 0 { x.unset("rot") } else { x.set("rot", &t.rot.to_string()) }
    let mut pair = |n: &str, a: &str, b: &str, v: (N, N)| { let c = child_mut(x, n, &order); c.set(a, &v.0.to_string()); c.set(b, &v.1.to_string()); };
    pair("a:off", "x", "y", (t.x, t.y)); pair("a:ext", "cx", "cy", (N(t.w.0.max(0)), N(t.h.0.max(0))));
    if let Some(c) = ch { pair("a:chOff", "x", "y", (c.x, c.y)); pair("a:chExt", "cx", "cy", (c.w, c.h)); }
}
/// The outline of a freeform drawn in the app: move, line, curve and close commands with absolute numbers.
fn cust_geom(g: &Geom) -> Xml {
    let mut list = e("a:pathLst");
    for p in &g.paths {
        let mut x = e("a:path").with("w", &p.w.to_string()).with("h", &p.h.to_string());
        if p.nofill { x.set("fill", "none"); }
        if p.nostroke { x.set("stroke", "0"); }
        let mut rest = p.d.as_str();
        while let Some(c) = rest.chars().next() {
            let end = rest[c.len_utf8()..].find(|c: char| c.is_ascii_alphabetic()).map_or(rest.len(), |i| i + c.len_utf8());
            let n: Vec<i64> = rest[c.len_utf8()..end].split(|c: char| c == ' ' || c == ',').filter_map(|s| s.parse::<f64>().ok()).map(|v| v.round() as i64).collect();
            rest = &rest[end..];
            let (tag, k) = match c { 'M' => ("a:moveTo", 2), 'L' => ("a:lnTo", 2), 'C' => ("a:cubicBezTo", 6), 'Q' => ("a:quadBezTo", 4), 'Z' => { x.push(e("a:close")); continue } _ => continue };
            for q in n.chunks_exact(k) { let mut s = e(tag); for v in q.chunks(2) { s.push(e("a:pt").with("x", &v[0].to_string()).with("y", &v[1].to_string())); } x.push(s); }
        }
        list.push(x);
    }
    let mut x = e("a:custGeom");
    for n in ["a:avLst", "a:gdLst", "a:ahLst", "a:cxnLst"] { x.push(e(n)); }
    x.child(e("a:rect").with("l", "0").with("t", "0").with("r", "r").with("b", "b")).child(list)
}
fn sp_pr(x: &mut Xml, old: &El, new: &El) {
    if old.xf != new.xf { match &new.xf { Some(t) => set_xf(child_mut(x, "a:xfrm", &SPPR), t, None), None => x.remove("a:xfrm") } }
    if old.geom != new.geom {
        let g = new.geom.as_ref().map(|g| if g.name == "custom" { cust_geom(g) } else { let mut l = e("a:avLst"); for (k, v) in &g.adj { l.push(e("a:gd").with("name", k).with("fmla", &format!("val {v}"))); } e("a:prstGeom").with("prst", &g.name).child(l) });
        put(x, &["a:custGeom", "a:prstGeom"], g, &SPPR);
    }
    if old.fill != new.fill { put(x, &FILLS, new.fill.as_ref().map(fill), &SPPR); }
    if old.line != new.line { let l = new.line.as_ref().map(|l| line_xml(x.get("a:ln"), l, "a:ln")); put(x, &["a:ln"], l, &SPPR); }
    let order = ["a:blur", "a:fillOverlay", "a:glow", "a:innerShdw", "a:outerShdw", "a:prstShdw", "a:reflection", "a:softEdge"];
    if old.glow != new.glow { put(child_mut(x, "a:effectLst", &SPPR), &["a:glow"], new.glow.as_ref().map(|g| e("a:glow").with("rad", &g.r.to_string()).child(color(&g.c))), &order); }
    if old.soft != new.soft { put(child_mut(x, "a:effectLst", &SPPR), &["a:softEdge"], new.soft.map(|s| e("a:softEdge").with("rad", &s.to_string())), &order); }
    if old.reflect != new.reflect {
        let r = new.reflect.as_ref().map(|r| e("a:reflection").with("blurRad", &r.blur.to_string()).with("stA", &r.a.to_string()).with("endA", "300").with("endPos", &r.end.to_string()).with("dist", &r.dist.to_string()).with("dir", "5400000").with("sy", "-100000").with("algn", "bl").with("rotWithShape", "0"));
        put(child_mut(x, "a:effectLst", &SPPR), &["a:reflection"], r, &order);
    }
    if old.shadow != new.shadow {
        let l = child_mut(x, "a:effectLst", &SPPR);
        l.remove("a:innerShdw");
        put(l, &["a:outerShdw"], None, &order);
        if let Some(s) = &new.shadow {
            let mut n = e(if s.inner { "a:innerShdw" } else { "a:outerShdw" }).with("blurRad", &s.blur.to_string()).with("dist", &s.dist.to_string()).with("dir", &s.dir.to_string());
            if !s.inner { n.set("algn", "ctr"); n.set("rotWithShape", "0"); }
            let slot = n.name.clone();
            put(l, &[slot.as_str()], Some(n.child(color(&s.c))), &order);
        }
    }
}

fn blank_el(n: &El) -> Xml {
    let nv = |tag: &str, c: Xml| e(tag).child(e("p:cNvPr").with("id", "0").with("name", "")).child(c).child(e("p:nvPr"));
    match n.kind.as_str() {
        "cxn" => e("p:cxnSp").child(nv("p:nvCxnSpPr", e("p:cNvCxnSpPr"))).child(e("p:spPr")),
        "pic" => e("p:pic").child(nv("p:nvPicPr", e("p:cNvPicPr").child(e("a:picLocks").with("noChangeAspect", "1")))).child(e("p:blipFill").child(e("a:blip")).child(e("a:stretch").child(e("a:fillRect")))).child(e("p:spPr")),
        "table" | "chart" | "smart" => e("p:graphicFrame").child(nv("p:nvGraphicFramePr", e("p:cNvGraphicFramePr").child(e("a:graphicFrameLocks").with("noGrp", "1")))).child(e("p:xfrm")).child(e("a:graphic").child(e("a:graphicData").with("uri", match n.kind.as_str() { "table" => "http://schemas.openxmlformats.org/drawingml/2006/table", "smart" => smart::NS_DGM, _ => crate::NS_C }))),
        "group" => e("p:grpSp").child(nv("p:nvGrpSpPr", e("p:cNvGrpSpPr"))).child(e("p:grpSpPr")),
        _ => { let mut c = e("p:cNvSpPr"); if n.tb { c.set("txBox", "1"); } if n.ph.is_some() { c.push(e("a:spLocks").with("noGrp", "1")); } e("p:sp").child(nv("p:nvSpPr", c)).child(e("p:spPr")) }
    }
}
fn table(old: Option<&Xml>, t: &Table) -> Xml {
    let mut x = e("a:tbl");
    let mut pr = old.and_then(|o| o.get("a:tblPr")).cloned().unwrap_or_else(|| e("a:tblPr"));
    for (k, v) in [("firstRow", t.first), ("lastRow", t.last), ("bandRow", t.band), ("firstCol", t.fcol), ("lastCol", t.lcol), ("bandCol", t.bcol)] { if v { pr.set(k, "1") } else { pr.unset(k) } }
    pr.remove("a:tableStyleId");
    if let Some(s) = &t.style { put(&mut pr, &["a:tableStyleId"], Some(e("a:tableStyleId").text(s)), &["a:effectLst", "a:effectDag", "a:tableStyle", "a:tableStyleId", "a:extLst"]); }
    x.push(pr);
    let mut g = e("a:tblGrid");
    // The column's extension holds an id that must not repeat, so it is only kept while the columns match.
    let cols: Vec<&Xml> = old.and_then(|o| o.get("a:tblGrid")).map(|g| g.all("a:gridCol").collect()).unwrap_or_default();
    for (i, w) in t.cols.iter().enumerate() { let mut c = if cols.len() == t.cols.len() { cols[i].clone() } else { e("a:gridCol") }; c.set("w", &w.to_string()); g.push(c); }
    x.push(g);
    let mut seen = HashSet::new();
    for r in &t.rows {
        // Two rows made from the same one must not both keep its id.
        let raw = r.raw.as_ref().filter(|s| seen.insert((*s).clone())).and_then(|s| from_str(s));
        let mut row = raw.unwrap_or_else(|| e("a:tr"));
        row.set("h", &r.h.to_string());
        let mut at = 0;
        for c in &r.cells {
            let mut y = e("a:tc");
            for (k, v) in [("rowSpan", c.rs), ("gridSpan", c.cs)] { if v.0 > 1 { y.set(k, &v.to_string()); } }
            if c.hm { y.set("hMerge", "1"); }
            if c.vm { y.set("vMerge", "1"); }
            let mut b = e("a:txBody");
            text_body(&mut b, &c.text);
            let mut p = c.raw.as_deref().and_then(from_str).unwrap_or_else(|| e("a:tcPr"));
            let order = ["a:lnL", "a:lnR", "a:lnT", "a:lnB", "a:lnTlToBr", "a:lnBlToTr", "a:cell3D", "a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill", "a:headers", "a:extLst"];
            for (k, v) in [("marL", c.ml), ("marR", c.mr), ("marT", c.mt), ("marB", c.mb)] { let o = read::num(&p, k); opt(&mut p, k, &o, &v); }
            let o = p.attr("vert").map(String::from); opt(&mut p, "vert", &o, &c.vert);
            let o = p.attr("anchor").map(String::from); opt(&mut p, "anchor", &o, &c.anchor);
            for (n, v) in [("a:lnL", &c.l), ("a:lnR", &c.r), ("a:lnT", &c.t), ("a:lnB", &c.b)] { if p.get(n).map(read::line).as_ref() != v.as_ref() { let l = v.as_ref().map(|v| line_xml(p.get(n), v, n)); put(&mut p, &[n], l, &order); } }
            if read::fill(&p) != c.fill { put(&mut p, &FILLS, c.fill.as_ref().map(fill), &order); }
            row.children.insert(at, Node::Element(y.child(b).child(p)));
            at += 1;
        }
        x.push(row);
    }
    x
}

struct W<'a> { base: &'a Package, out: Package, names: HashMap<String, String>, used: HashSet<String>, types: Vec<(String, String)>, notes_master: Option<String> }
impl W<'_> {
    fn claim(&mut self, id: &str, prefix: &str) -> String {
        let part = if self.base.parts.contains_key(id) && !self.used.contains(id) && id.starts_with(prefix) { id.to_string() }
            else { (1..).map(|i| format!("{prefix}{i}.xml")).find(|n| !self.out.parts.contains_key(n) && !self.used.contains(n)).unwrap_or_default() };
        self.used.insert(part.clone());
        self.names.insert(id.into(), part.clone());
        part
    }
    fn ty(&mut self, part: &str, kind: &str) { if !self.base.parts.contains_key(part) { self.types.push((part.into(), format!("application/vnd.openxmlformats-officedocument.{kind}+xml"))); } }
    fn target(&self, t: &str) -> Option<String> {
        if let Some(n) = self.names.get(t) { return Some(n.clone()); }
        // A slide that is not among the names was deleted.
        (self.out.parts.contains_key(t) && !t.starts_with("ppt/slides/")).then(|| t.to_string())
    }
    /// Turns what elements point at back into relationship ids of this part, then writes both.
    fn finish(&mut self, part: &str, mut root: Xml, first: &[(&str, String)], left: &[Leftover]) {
        let mut rels: Vec<Rel> = vec![];
        let add = |rels: &mut Vec<Rel>, r: Rel| -> String {
            if let Some(o) = rels.iter().find(|o| o.kind == r.kind && o.target == r.target && o.external == r.external) { return o.id.clone(); }
            let id = format!("rId{}", rels.len() + 1); rels.push(Rel { id: id.clone(), ..r }); id
        };
        for (k, t) in first { add(&mut rels, Rel { id: String::new(), kind: format!("{REL}{k}"), target: t.clone(), external: false }); }
        fn dead(w: &W, x: &Xml) -> bool { matches!(x.name.as_str(), "a:hlinkClick" | "a:hlinkHover" | "a:hlinkMouseOver") && x.attr("r:id").and_then(untoken).is_some_and(|r| !r.external && w.target(&r.target).is_none()) }
        fn bind(w: &W, x: &mut Xml, rels: &mut Vec<Rel>, add: &dyn Fn(&mut Vec<Rel>, Rel) -> String) {
            x.children.retain(|c| !matches!(c, Node::Element(e) if dead(w, e)));
            for (_, v) in &mut x.attrs { if let Some(mut r) = untoken(v) { if !r.external { match w.target(&r.target) { Some(t) => r.target = t, None => { *v = String::new(); continue; } } } *v = add(rels, r); } }
            for c in x.elements_mut() { bind(w, c, rels, add); }
        }
        bind(self, &mut root, &mut rels, &add);
        for l in left { if l.ext || self.target(&l.target).is_some() { add(&mut rels, Rel { id: String::new(), kind: l.kind.clone(), target: self.target(&l.target).unwrap_or(l.target.clone()), external: l.ext }); } }
        let mut drawn = vec![];
        fn diagrams(x: &mut Xml, out: &mut Vec<(String, String)>) { if x.name == "dgm:relIds" { if let (Some(d), Some(id)) = (x.attr("r:dm").map(String::from), x.attr("r:draw").map(String::from)) { out.push((d, id)); } x.unset("r:draw"); } for c in x.elements_mut() { diagrams(c, out); } }
        diagrams(&mut root, &mut drawn);
        for (d, id) in drawn { let Some(p) = rels.iter().find(|r| r.id == d).map(|r| r.target.clone()) else { continue }; if let Some(Ok(mut x)) = self.out.xml(&p) { if smart::drawing_id(&x).as_ref() != Some(&id) { smart::point(&mut x, &id); self.out.set_xml(&p, &x); } } }
        declare(&mut root);
        self.out.set_xml(part, &root);
        if rels.is_empty() { self.out.parts.remove(&rels_path(part)); } else { self.out.set_rels(part, &rels); }
    }
    fn el(&mut self, n: &El) -> Xml {
        let mut x = n.raw.as_deref().and_then(from_str).unwrap_or_else(|| blank_el(n));
        let old = read::el(&x, self.base);
        let was = read::math(&x).cloned().map(|s| std::mem::replace(&mut x, s));
        if n.kind == "other" { if let (true, Some(t)) = (old.xf != n.xf, &n.xf) { move_all(&mut x, t); } if old.id != n.id { renumber(&mut x, old.id, n.id); } return x; }
        if let Some(v) = x.elements_mut().find(|e| e.name.starts_with("p:nv")) {
            if let Some(c) = v.get_mut("p:cNvPr") {
                c.set("id", &n.id.to_string());
                if old.name != n.name || old.name.is_empty() { c.set("name", &n.name); }
                opt(c, "descr", &old.alt, &n.alt); set_flag(c, "hidden", old.hidden, n.hidden);
                if old.link != n.link { put(c, &["a:hlinkClick"], n.link.as_ref().map(|l| link_xml("a:hlinkClick", l)), &["a:hlinkClick", "a:hlinkHover", "a:extLst"]); }
            }
            if old.ph != n.ph { if let Some(p) = v.get_mut("p:nvPr") { put(p, &["p:ph"], n.ph.as_ref().map(|h| {
                let mut y = e("p:ph");
                if h.t != "obj" { y.set("type", &h.t); }
                if let Some(o) = &h.orient { y.set("orient", o); }
                if let Some(s) = &h.sz { y.set("sz", s); }
                if let Some(i) = h.idx { y.set("idx", &i.to_string()); }
                y
            }), &["p:ph", "a:audioCd", "a:wavAudioFile", "a:audioFile", "a:videoFile", "p:custDataLst", "p:extLst"]); } }
            if let Some(m) = n.media.as_ref().filter(|_| n.raw.is_none()) {
                // PowerPoint 2010 and later play the embedded copy; older versions follow the link. Both point at one part.
                let part = m.part.clone().unwrap_or_default();
                let tok = |kind: String| token(&Rel { id: String::new(), kind, target: part.clone(), external: false });
                if let Some(p) = v.get_mut("p:nvPr") {
                    p.push(e(&format!("a:{}File", m.kind)).with("r:link", &tok(format!("{REL}{}", m.kind))));
                    p.push(e("p:extLst").child(e("p:ext").with("uri", "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}").child(e("p14:media").with("xmlns:p14", NS_P14).with("r:embed", &tok("http://schemas.microsoft.com/office/2007/relationships/media".into())))));
                }
            }
            if let Some(c) = v.get_mut("p:cNvCxnSpPr") {
                let end = |k: &str, v: &[N]| (v.len() == 2).then(|| e(k).with("id", &v[0].to_string()).with("idx", &v[1].to_string()));
                let order = ["a:cxnSpLocks", "a:stCxn", "a:endCxn", "a:extLst"];
                if old.st != n.st { put(c, &["a:stCxn"], end("a:stCxn", &n.st), &order); }
                if old.en != n.en { put(c, &["a:endCxn"], end("a:endCxn", &n.en), &order); }
            }
        }
        match n.kind.as_str() {
            "smart" => {
                if let (true, Some(t)) = (old.xf != n.xf, &n.xf) { set_xf(child_mut(&mut x, "p:xfrm", &["p:nvGraphicFramePr", "p:xfrm", "a:graphic"]), t, None); }
                self.smart(&mut x, n);
            }
            "table" | "chart" => {
                if let (true, Some(t)) = (old.xf != n.xf, &n.xf) { set_xf(child_mut(&mut x, "p:xfrm", &["p:nvGraphicFramePr", "p:xfrm", "a:graphic"]), t, None); }
                let chart = n.chart.as_ref().map(|c| self.chart(c));
                if let Some(d) = x.get_mut("a:graphic").and_then(|g| g.get_mut("a:graphicData")) {
                    if let Some(t) = n.table.as_ref().filter(|t| old.table.as_ref() != Some(*t)) { let new = table(d.get("a:tbl"), t); put(d, &["a:tbl"], Some(new), &["a:tbl"]); }
                    if let Some(part) = chart { child_mut(d, "c:chart", &["c:chart"]).set("r:id", &token(&Rel { id: String::new(), kind: format!("{REL}chart"), target: part, external: false })); }
                }
            }
            "group" => {
                if let Some(g) = x.get_mut("p:grpSpPr") {
                    if let (true, Some(t)) = ((&old.xf, &old.ch) != (&n.xf, &n.ch), &n.xf) { set_xf(child_mut(g, "a:xfrm", &SPPR), t, Some(n.ch.as_ref().unwrap_or(t))); }
                    if old.fill != n.fill { put(g, &FILLS, n.fill.as_ref().map(fill), &SPPR); }
                }
                let kids: Vec<Node> = n.kids.iter().map(|k| Node::Element(self.el(k))).collect();
                insert_shapes(&mut x, kids);
            }
            _ => {
                let order = ["p:nvSpPr", "p:nvPicPr", "p:nvCxnSpPr", "p:blipFill", "p:spPr", "p:style", "p:txBody", "p:extLst"];
                sp_pr(child_mut(&mut x, "p:spPr", &order), &old, n);
                if old.text != n.text { match &n.text { Some(t) => text_body(child_mut(&mut x, "p:txBody", &order), t), None => x.remove("p:txBody") } }
                if let (true, Some(p)) = (old.pic != n.pic, &n.pic) {
                    let was = old.pic.clone().unwrap_or_default();
                    let b = child_mut(&mut x, "p:blipFill", &order);
                    let bo = ["a:blip", "a:srcRect", "a:tile", "a:stretch"];
                    let blip = child_mut(b, "a:blip", &bo);
                    if was.media != p.media { blip.set("r:embed", &media_token(p.media.as_deref().unwrap_or(""))); blip.remove("a:extLst"); }
                    if (was.bright, was.contrast) != (p.bright, p.contrast) { blip.remove("a:lum"); if (p.bright.0, p.contrast.0) != (0, 0) { blip.children.insert(0, Node::Element(e("a:lum").with("bright", &p.bright.to_string()).with("contrast", &p.contrast.to_string()))); } }
                    if was.gray != p.gray { blip.remove("a:grayscl"); if p.gray { blip.children.insert(0, Node::Element(e("a:grayscl"))); } }
                    if was.duo != p.duo { blip.remove("a:duotone"); if p.duo.len() == 2 { blip.children.insert(0, Node::Element(e("a:duotone").child(color(&p.duo[0])).child(color(&p.duo[1])))); } }
                    if was.clear != p.clear {
                        blip.remove("a:clrChange");
                        if let Some(c) = &p.clear { let mut to = c.clone(); to.m.push(("alpha".into(), N(0))); blip.children.insert(0, Node::Element(e("a:clrChange").child(e("a:clrFrom").child(color(c))).child(e("a:clrTo").child(color(&to))))); }
                    }
                    if was.alpha != p.alpha { blip.remove("a:alphaModFix"); if let Some(a) = p.alpha { blip.children.insert(0, Node::Element(e("a:alphaModFix").with("amt", &a.to_string()))); } }
                    if was.crop != p.crop { put(b, &["a:srcRect"], (p.crop.len() == 4).then(|| e("a:srcRect").with("l", &p.crop[0].to_string()).with("t", &p.crop[1].to_string()).with("r", &p.crop[2].to_string()).with("b", &p.crop[3].to_string())), &bo); }
                }
            }
        }
        with_fallback(x, was, &old, n)
    }
    /// Writes a chart where it was, or beside it when it is a copy or new, and returns the part.
    fn chart(&mut self, c: &Chart) -> String {
        let had = c.part.clone().filter(|p| self.base.parts.contains_key(p));
        if let Some(p) = &had {
            if self.used.insert(p.clone()) {
                if chart::read(self.base, p).as_ref() != Some(c) { chart::write(&mut self.out, p, c); }
                return p.clone();
            }
        }
        let part = self.out.free_name("ppt/charts/chart", ".xml");
        self.used.insert(part.clone());
        if let Some(p) = &had {
            self.out.parts.insert(part.clone(), self.base.parts[p].clone());
            // A copy needs its own workbook, or editing one chart in PowerPoint would change the other.
            let rels = self.base.rels(p).into_iter().map(|mut r| {
                if let (false, Some(d)) = (r.external, self.base.parts.get(&r.target)) { let (stem, ext) = r.target.rsplit_once('.').unwrap_or((&r.target, "bin")); let n = self.out.free_name(&format!("{stem}_"), &format!(".{ext}")); self.out.parts.insert(n.clone(), d.clone()); if ext == "xml" { if let Some(t) = content_type(self.base, &r.target) { self.types.push((n.clone(), t)); } } r.target = n; }
                r
            }).collect::<Vec<_>>();
            self.out.set_rels(&part, &rels);
        }
        self.types.push((part.clone(), "application/vnd.openxmlformats-officedocument.drawingml.chart+xml".into()));
        if chart::read(self.base, had.as_deref().unwrap_or("")).map(|o| Chart { part: None, ..o }) != Some(Chart { part: None, ..c.clone() }) { chart::write(&mut self.out, &part, c); }
        part
    }
    /// Writes the parts of a diagram that changed, or all of them when it is a copy or new, and points the frame at them.
    fn smart(&mut self, x: &mut Xml, n: &El) {
        let Some(s) = &n.smart else { return };
        let was = read::diagram(x, self.base);
        let had = |a: &str| smart::part(x, a).filter(|p| self.base.parts.contains_key(p));
        let parts: Vec<Option<String>> = smart::PARTS.iter().map(|p| had(p.0)).collect();
        let copy = parts[0].as_ref().is_none_or(|p| self.used.contains(p));
        if !copy && was.as_ref().is_some_and(|w| w.0 == *s && w.1 == n.kids) { self.used.extend(parts.into_iter().flatten()); return; }
        let mut to = e("dgm:relIds").with("xmlns:dgm", smart::NS_DGM);
        for ((attr, rel, name, ty), had) in smart::PARTS.iter().zip(parts) {
            let part = had.clone().filter(|_| !copy).unwrap_or_else(|| { let p = self.out.free_name(&format!("ppt/diagrams/{name}"), ".xml"); self.types.push((p.clone(), ty.to_string())); p });
            self.used.insert(part.clone());
            if let Some(p) = had.as_ref().filter(|p| **p != part) { self.out.parts.insert(part.clone(), self.base.parts[p].clone()); let r = self.base.rels(p); if !r.is_empty() { self.out.set_rels(&part, &r); } }
            let old = |f: fn(&Smart) -> &String| was.as_ref().is_some_and(|w| f(&w.0) == f(s)) && had.is_some();
            let text = match *name {
                "data" => { let o = had.as_ref().and_then(|p| self.base.xml(p)).and_then(Result::ok); if was.as_ref().map(|w| &w.0) != Some(s) { let d = smart::data(o.as_ref(), s); self.out.set_xml(&part, &d); } None }
                "layout" => (!old(|s| &s.layout)).then(|| layouts::layout(&s.layout)).flatten(),
                "quickStyle" => (!old(|s| &s.style)).then(|| layouts::style(&s.style)),
                "colors" => (!old(|s| &s.color)).then(|| layouts::colors(&s.color)),
                _ => {
                    if n.kids.is_empty() && had.is_none() { continue; }
                    if was.as_ref().is_none_or(|w| w.1 != n.kids) { let v = n.kids.iter().map(|k| self.el(&El { raw: None, ..k.clone() })).collect(); let d = smart::picture(v, &n.kids, s); self.finish(&part, d, &[], &[]); }
                    None
                }
            };
            if let Some(t) = text { self.out.parts.insert(part.clone(), t.into_bytes()); }
            to.set(attr, &token(&Rel { id: String::new(), kind: smart::kind(rel), target: part, external: false }));
        }
        if let Some(g) = x.get_mut("a:graphic").and_then(|g| g.get_mut("a:graphicData")) { put(g, &["dgm:relIds"], Some(to), &["dgm:relIds"]); }
    }
    /// What slides, layouts and masters share: name, background, objects and colour map.
    fn page(&mut self, tag: &str, raw: &Option<String>, name: Option<&str>, els: &[El], bg: &Option<Fill>, nomaster: bool) -> Xml {
        let mut x = raw.as_deref().and_then(from_str).unwrap_or_else(|| {
            let mut x = e(tag).with("xmlns:a", NS_A).with("xmlns:r", NS_R).with("xmlns:p", NS_P).child(e("p:cSld").child(e("p:spTree").child(e("p:nvGrpSpPr").child(e("p:cNvPr").with("id", "1").with("name", "")).child(e("p:cNvGrpSpPr")).child(e("p:nvPr"))).child(e("p:grpSpPr"))));
            if tag != "p:sldMaster" { x.push(e("p:clrMapOvr").child(e("a:masterClrMapping"))); }
            x
        });
        let was = read::flag(&x, "showMasterSp") == Some(false);
        if was != nomaster { if nomaster { x.set("showMasterSp", "0") } else { x.unset("showMasterSp") } }
        let kids: Vec<Node> = els.iter().map(|k| Node::Element(self.el(k))).collect();
        let old = read::page_bg(&x);
        let c = child_mut(&mut x, "p:cSld", &["p:cSld"]);
        if let Some(n) = name { c.set("name", n); }
        if old != *bg {
            let b = bg.as_ref().map(|f| e("p:bg").child(if f.t == "ref" { e("p:bgRef").with("idx", &f.idx.to_string()).child(color(f.c.as_ref().unwrap_or(&Color { c: "bg1".into(), m: vec![] }))) } else { e("p:bgPr").child(fill(f)).child(e("a:effectLst")) }));
            put(c, &["p:bg"], b, &["p:bg", "p:spTree"]);
        }
        insert_shapes(child_mut(c, "p:spTree", &["p:bg", "p:spTree", "p:custDataLst"]), kids);
        x
    }
    fn notes(&mut self, s: &Slide, slide: &str) -> Option<String> {
        let had = s.notespart.clone().filter(|p| self.base.parts.contains_key(p) && !self.used.contains(p));
        let words = s.notes.as_ref().filter(|n| n.paras.iter().any(|p| p.runs.iter().any(|r| !r.t.is_empty())));
        if had.is_none() && words.is_none() { return None; }
        let empty = Text::default();
        let t = s.notes.as_ref().unwrap_or(&empty);
        let is_body = |x: &Xml| read::nv(x).and_then(|n| n.at("p:nvPr/p:ph")).is_some_and(|p| p.attr("type") == Some("body"));
        if let Some(part) = had {
            self.used.insert(part.clone());
            let mut x = self.base.xml(&part)?.ok()?;
            if let Some(b) = x.get_mut("p:cSld").and_then(|c| c.get_mut("p:spTree")).and_then(|t| t.elements_mut().find(|e| is_body(e))) {
                let b = child_mut(b, "p:txBody", &["p:nvSpPr", "p:spPr", "p:style", "p:txBody"]);
                // Relationship ids stay as they are here, so only a real change is written.
                let plain = |t: &Text| t.paras.iter().map(|p| p.runs.iter().map(|r| r.t.as_str()).collect::<String>()).collect::<Vec<_>>();
                if plain(&read::text_body(b)) != plain(t) { let mut t = t.clone(); for p in &mut t.paras { for r in &mut p.runs { if r.p.link.is_some() { r.p = RProps::default(); } } } text_body(b, &t); self.out.set_xml(&part, &x); }
            }
            let mut rels = self.base.rels(&part);
            for r in &mut rels { if r.kind.ends_with("/slide") { r.target = slide.into(); } }
            self.out.set_rels(&part, &rels);
            return Some(part);
        }
        let master = self.notes_master();
        let part = self.out.free_name("ppt/notesSlides/notesSlide", ".xml");
        self.used.insert(part.clone());
        let ph = |id: &str, name: &str, t: &str, idx: &str| { let mut h = e("p:ph").with("type", t); if !idx.is_empty() { h.set("idx", idx); } e("p:sp").child(e("p:nvSpPr").child(e("p:cNvPr").with("id", id).with("name", name)).child(e("p:cNvSpPr").child(e("a:spLocks").with("noGrp", "1"))).child(e("p:nvPr").child(h))).child(e("p:spPr")) };
        let mut b = e("p:txBody");
        text_body(&mut b, t);
        let mut root = self.page("p:notes", &None, None, &[], &None, false);
        if let Some(t) = root.get_mut("p:cSld").and_then(|c| c.get_mut("p:spTree")) { t.push(ph("2", "Slide Image Placeholder 1", "sldImg", "")); t.push(ph("3", "Notes Placeholder 2", "body", "1").child(b)); }
        self.types.push((part.clone(), "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml".into()));
        self.finish(&part, root, &[("notesMaster", master), ("slide", slide.into())], &[]);
        Some(part)
    }
    fn notes_master(&mut self) -> String {
        if let Some(m) = &self.notes_master { return m.clone(); }
        let (part, th) = ("ppt/notesMasters/notesMaster1.xml".to_string(), self.out.free_name("ppt/theme/theme", ".xml"));
        self.out.set_xml(&th, &new_theme(&Theme { name: "Notes".into(), major: "Calibri".into(), minor: "Calibri".into(), ..Theme::default() }));
        self.types.push((th.clone(), "application/vnd.openxmlformats-officedocument.theme+xml".into()));
        self.types.push((part.clone(), "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml".into()));
        let sp = |id: &str, name: &str, ph: &str, y: &str, h: &str, body: &str| format!(r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph type="{ph}" idx="{id}"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="685800" y="{y}"/><a:ext cx="5486400" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>{body}</p:sp>"#);
        let xml = format!(r#"<p:notesMaster xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}"><p:cSld><p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}{}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:notesStyle><a:lvl1pPr><a:defRPr sz="1200"/></a:lvl1pPr></p:notesStyle></p:notesMaster>"#,
            sp("2", "Slide Image Placeholder 1", "sldImg", "1143000", "3086100", ""), sp("3", "Notes Placeholder 2", "body", "4400550", "3600450", "<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Notes</a:t></a:r></a:p></p:txBody>"));
        if let Some(x) = from_str(&xml) { self.finish(&part, x, &[("theme", th)], &[]); }
        self.notes_master = Some(part.clone());
        part
    }
}
fn content_type(p: &Package, part: &str) -> Option<String> { p.xml("[Content_Types].xml")?.ok()?.all("Override").find(|o| o.attr("PartName") == Some(&format!("/{part}"))).and_then(|o| o.attr("ContentType")).map(Into::into) }
fn rels_path(part: &str) -> String { let (d, f) = part.rsplit_once('/').unwrap_or(("", part)); format!("{d}/_rels/{f}.rels").trim_start_matches('/').into() }
fn insert_shapes(x: &mut Xml, kids: Vec<Node>) {
    let at = x.children.iter().position(|c| matches!(c, Node::Element(e) if e.name == "p:extLst")).unwrap_or(x.children.len());
    x.children.splice(at..at, kids);
}
/// Content the model does not describe can still be moved: every version of it gets the new place.
fn move_all(x: &mut Xml, t: &Xf) {
    if let Some(f) = x.get_mut("p:xfrm") { return set_xf(f, t, None); }
    for n in ["p:spPr", "p:grpSpPr"] { if let Some(p) = x.get_mut(n) { if p.get("a:xfrm").is_some() || n == "p:spPr" { return set_xf(child_mut(p, "a:xfrm", &SPPR), t, None); } } }
    for c in x.elements_mut() { if matches!(c.name.as_str(), "mc:Choice" | "mc:Fallback") || read::is_shape(&c.name) { move_all(c, t); } }
}
fn renumber(x: &mut Xml, old: N, new: N) { if x.name == "p:cNvPr" && read::num(x, "id") == Some(old) { x.set("id", &new.to_string()); } for c in x.elements_mut() { renumber(c, old, new); } }
/// Pieces copied from other files can use prefixes this part has not declared.
fn declare(root: &mut Xml) {
    const KNOWN: [(&str, &str); 13] = [("m", "http://schemas.openxmlformats.org/officeDocument/2006/math"), ("mc", NS_MC), ("p14", NS_P14), ("c", crate::NS_C), ("v", "urn:schemas-microsoft-com:vml"), ("a14", NS_A14), ("a16", "http://schemas.microsoft.com/office/drawing/2014/main"), ("p15", "http://schemas.microsoft.com/office/powerpoint/2012/main"), ("p159", "http://schemas.microsoft.com/office/powerpoint/2015/09/main"), ("asvg", "http://schemas.microsoft.com/office/drawing/2016/SVG/main"), ("dgm", "http://schemas.openxmlformats.org/drawingml/2006/diagram"), ("a", NS_A), ("r", NS_R)];
    fn missing(x: &Xml, scope: &HashSet<String>, out: &mut HashSet<String>) {
        let mut s = scope.clone();
        for (k, _) in &x.attrs { if let Some(p) = k.strip_prefix("xmlns:") { s.insert(p.into()); } }
        let mut see = |n: &str| if let Some((p, _)) = n.split_once(':') { if p != "xml" && p != "xmlns" && !s.contains(p) { out.insert(p.into()); } };
        see(&x.name);
        for (k, v) in &x.attrs { see(k); if k == "Requires" { for p in v.split_whitespace() { see(&format!("{p}:")); } } }
        for c in x.elements() { missing(c, &s, out); }
    }
    let mut out = HashSet::new();
    missing(root, &HashSet::new(), &mut out);
    for (p, ns) in KNOWN { if out.contains(p) { root.set(&format!("xmlns:{p}"), ns); } }
}

const SCHEME: [&str; 12] = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"];
fn new_theme(t: &Theme) -> Xml {
    let fallback = ["000000", "FFFFFF", "44546A", "E7E6E6", "4472C4", "ED7D31", "A5A5A5", "FFC000", "5B9BD5", "70AD47", "0563C1", "954F72"];
    let mut clr = e("a:clrScheme").with("name", &t.name);
    for (k, f) in SCHEME.iter().zip(fallback) { clr.push(e(&format!("a:{k}")).child(e("a:srgbClr").with("val", &t.colors.get(*k).map_or(f.into(), |c| c.trim_start_matches('#').to_uppercase())))); }
    let font = |tag: &str, f: &str| e(tag).child(e("a:latin").with("typeface", f)).child(e("a:ea").with("typeface", "")).child(e("a:cs").with("typeface", ""));
    let ph = || e("a:solidFill").child(e("a:schemeClr").with("val", "phClr"));
    let three = |tag: &str, x: &dyn Fn(usize) -> Xml| { let mut l = e(tag); for i in 0..3 { l.push(x(i)); } l };
    let fmt = e("a:fmtScheme").with("name", "Office").child(three("a:fillStyleLst", &|_| ph()))
        .child(three("a:lnStyleLst", &|i| e("a:ln").with("w", ["6350", "12700", "19050"][i]).with("cap", "flat").with("cmpd", "sng").with("algn", "ctr").child(ph()).child(e("a:prstDash").with("val", "solid"))))
        .child(three("a:effectStyleLst", &|_| e("a:effectStyle").child(e("a:effectLst")))).child(three("a:bgFillStyleLst", &|_| ph()));
    e("a:theme").with("xmlns:a", NS_A).with("name", &t.name).child(e("a:themeElements").child(clr).child(e("a:fontScheme").with("name", &t.name).child(font("a:majorFont", &t.major)).child(font("a:minorFont", &t.minor))).child(fmt)).child(e("a:objectDefaults")).child(e("a:extraClrSchemeLst"))
}
fn patch_theme(x: &mut Xml, old: &Theme, t: &Theme) {
    if old.name != t.name { x.set("name", &t.name); }
    let Some(el) = x.get_mut("a:themeElements") else { return };
    if let Some(c) = el.get_mut("a:clrScheme") { for (k, v) in &t.colors { if old.colors.get(k) != Some(v) { if let Some(s) = c.get_mut(&format!("a:{k}")) { s.children = vec![Node::Element(e("a:srgbClr").with("val", &v.trim_start_matches('#').to_uppercase()))]; } } } }
    if let Some(f) = el.get_mut("a:fontScheme") { for (k, a, b) in [("a:majorFont", &old.major, &t.major), ("a:minorFont", &old.minor, &t.minor)] { if a != b { if let Some(l) = f.get_mut(k).and_then(|m| m.get_mut("a:latin")) { l.unset("panose"); l.set("typeface", b); } } } }
}

/// Writes the deck into a copy of the package it came from.
pub fn write(base: &Package, deck: &Deck) -> Result<Package, String> {
    let main = main_part(base)?;
    let mut w = W { base, out: base.clone(), names: HashMap::new(), used: HashSet::new(), types: vec![], notes_master: None };
    let mut pres = base.xml(&main).ok_or("This file is not a presentation.")??;
    let mut rels = base.rels(&main);
    w.notes_master = rels.iter().find(|r| r.kind.ends_with("/notesMaster")).map(|r| r.target.clone());
    let had_notes = w.notes_master.is_some();
    // Every part gets its name first, because slides and layouts point at each other.
    for m in &deck.masters { w.claim(&m.id, "ppt/slideMasters/slideMaster"); w.claim(&m.theme.id, "ppt/theme/theme"); for l in &m.layouts { w.claim(&l.id, "ppt/slideLayouts/slideLayout"); } }
    for s in &deck.slides { w.claim(&s.id, "ppt/slides/slide"); }

    let mut master_ids = vec![];
    // Masters and layouts share one range of numbers.
    let mut next = 2147483648i64;
    for m in &deck.masters {
        let (part, th) = (w.names[&m.id].clone(), w.names[&m.theme.id].clone());
        if base.parts.contains_key(&th) { let old = read::theme(base, &th); if old != m.theme { if let Some(Ok(mut x)) = base.xml(&th) { patch_theme(&mut x, &old, &m.theme); w.out.set_xml(&th, &x); } } }
        else { w.out.set_xml(&th, &new_theme(&m.theme)); w.ty(&th, "theme"); }
        master_ids.push((next, part.clone()));
        next += 1;
        let mut list = e("p:sldLayoutIdLst");
        for l in &m.layouts {
            let lp = w.names[&l.id].clone();
            let mut x = w.page("p:sldLayout", &l.raw, Some(&l.name), &l.els, &l.bg, l.nomaster);
            if l.raw.is_none() { if l.t != "cust" { x.set("type", &l.t); } x.set("preserve", "1"); }
            w.ty(&lp, "presentationml.slideLayout");
            w.finish(&lp, x, &[("slideMaster", part.clone())], &l.rels);
            list.push(e("p:sldLayoutId").with("id", &next.to_string()).with("r:id", &token(&Rel { id: String::new(), kind: format!("{REL}slideLayout"), target: lp, external: false })));
            next += 1;
        }
        let mut x = w.page("p:sldMaster", &m.raw, None, &m.els, &m.bg, false);
        let order = ["p:cSld", "p:clrMap", "p:sldLayoutIdLst", "mc:AlternateContent", "p:transition", "p:timing", "p:hf", "p:txStyles", "p:extLst"];
        if m.raw.is_none() { let mut c = e("p:clrMap"); for (k, v) in &m.map { c.set(k, v); } put(&mut x, &["p:clrMap"], Some(c), &order); }
        put(&mut x, &["p:sldLayoutIdLst"], Some(list), &order);
        let st = child_mut(&mut x, "p:txStyles", &order);
        for (k, v) in [("p:titleStyle", &m.title), ("p:bodyStyle", &m.body), ("p:otherStyle", &m.other)] { if read::levels(st.get(k)) != *v || st.get(k).is_none() { put(st, &[k], Some(levels(v, k)), &["p:titleStyle", "p:bodyStyle", "p:otherStyle"]); } }
        w.ty(&part, "presentationml.slideMaster");
        w.finish(&part, x, &[("theme", th)], &m.rels);
    }

    let mut slide_ids: Vec<(i64, String)> = vec![];
    // Comments that nobody touched stay as they are. The old form gives way to the current one in the whole file at once, since PowerPoint does not mix them.
    let talk = |s: &Slide| -> Vec<Leftover> { base.rels(&s.id).into_iter().filter(|r| r.kind.ends_with("/comments")).map(|r| Leftover { kind: r.kind, target: r.target, ext: false }).collect() };
    let same: Vec<bool> = deck.slides.iter().enumerate().map(|(i, s)| { let t: Vec<String> = talk(s).into_iter().map(|l| l.target).collect(); s.comments == comments::read(base, &main, &t) && !deck.slides[..i].iter().any(|o| o.id == s.id) }).collect();
    let old_form = deck.slides.iter().any(|s| talk(s).iter().any(|l| l.kind != comments::KIND)) && same.contains(&false);
    let mut pen = comments::Writer::new(base, &main);
    for (at, s) in deck.slides.iter().enumerate() {
        let part = w.names[&s.id].clone();
        let mut x = w.page("p:sld", &s.raw, None, &s.els, &s.bg, s.nomaster);
        if (read::flag(&x, "show") == Some(false)) != s.hidden { if s.hidden { x.set("show", "0") } else { x.unset("show") } }
        timing::write_trans(&mut x, &s.trans);
        timing::write(&mut x, s);
        let layout = w.names.get(&s.layout).cloned().or_else(|| deck.masters.first().and_then(|m| m.layouts.first()).map(|l| w.names[&l.id].clone())).ok_or("This presentation has no slide layouts, so it cannot be saved.")?;
        let mut first = vec![("slideLayout", layout)];
        if let Some(n) = w.notes(s, &part) { first.push(("notesSlide", n)); }
        w.ty(&part, "presentationml.slide");
        let free = |n: i64| n >= 256 && slide_ids.iter().all(|i| i.0 != n);
        let id = if free(s.sid.0) { s.sid.0 } else { let top = deck.slides.iter().map(|s| s.sid.0).chain(slide_ids.iter().map(|i| i.0)).max().unwrap_or(255).max(255); top + 1 };
        let mut left = s.rels.clone();
        if same[at] && !old_form { left.extend(talk(s)); }
        else if !s.comments.is_empty() {
            let cid = comments::creation(&mut x);
            let c = pen.part(&s.comments, &cid, id);
            let name = w.out.free_name("ppt/comments/modernComment_", ".xml");
            w.out.set_xml(&name, &c);
            w.types.push((name.clone(), "application/vnd.ms-powerpoint.comments+xml".into()));
            left.push(Leftover { kind: comments::KIND.into(), target: name, ext: false });
        }
        w.finish(&part, x, &first, &left);
        slide_ids.push((id, part));
    }

    // The presentation part: lists of masters and slides, size and sections.
    rels.retain(|r| !(r.kind.ends_with("/slide") && !slide_ids.iter().any(|s| s.1 == r.target)) && !(r.kind.ends_with("/slideMaster") && !master_ids.iter().any(|m| m.1 == r.target)));
    if deck.masters.first().is_some_and(|m| !base.parts.contains_key(&m.theme.id)) { rels.retain(|r| !r.kind.ends_with("/theme")); rels.push(Rel { id: free_id(&rels), kind: format!("{REL}theme"), target: w.names[&deck.masters[0].theme.id].clone(), external: false }); }
    if old_form { rels.retain(|r| !r.kind.ends_with("/commentAuthors")); }
    let id = free_id(&rels);
    if let Some(p) = pen.finish(&mut w.out, &mut rels, id) { w.types.push((p, "application/vnd.ms-powerpoint.authors+xml".into())); }
    let mut rid = |kind: &str, t: &str| -> String { if let Some(r) = rels.iter().find(|r| r.kind.ends_with(&format!("/{kind}")) && r.target == t) { return r.id.clone(); } let id = free_id(&rels); rels.push(Rel { id: id.clone(), kind: format!("{REL}{kind}"), target: t.into(), external: false }); id };
    let order = ["p:sldMasterIdLst", "p:notesMasterIdLst", "p:handoutMasterIdLst", "p:sldIdLst", "p:sldSz", "p:notesSz", "p:smartTags", "p:embeddedFontLst", "p:custShowLst", "p:photoAlbum", "p:custDataLst", "p:kinsoku", "p:defaultTextStyle", "p:modifyVerifier", "p:extLst"];
    let mut ml = e("p:sldMasterIdLst");
    for (id, t) in &master_ids { ml.push(e("p:sldMasterId").with("id", &id.to_string()).with("r:id", &rid("slideMaster", t))); }
    put(&mut pres, &["p:sldMasterIdLst"], Some(ml), &order);
    if let (false, Some(n)) = (had_notes, w.notes_master.clone()) { put(&mut pres, &["p:notesMasterIdLst"], Some(e("p:notesMasterIdLst").child(e("p:notesMasterId").with("r:id", &rid("notesMaster", &n)))), &order); }
    let mut sl = e("p:sldIdLst");
    for (id, t) in &slide_ids { sl.push(e("p:sldId").with("id", &id.to_string()).with("r:id", &rid("slide", t))); }
    put(&mut pres, &["p:sldIdLst"], (!slide_ids.is_empty()).then_some(sl), &order);
    let sz = child_mut(&mut pres, "p:sldSz", &order);
    if (read::num(sz, "cx"), read::num(sz, "cy")) != (Some(deck.w), Some(deck.h)) { sz.set("cx", &deck.w.to_string()); sz.set("cy", &deck.h.to_string()); sz.unset("type"); }
    let was = read::num(&pres, "firstSlideNum"); opt(&mut pres, "firstSlideNum", &was, &deck.first);
    let mut shows = e("p:custShowLst");
    for c in &deck.customs {
        let mut l = e("p:sldLst");
        for s in &c.slides { if let Some(r) = w.names.get(s).and_then(|t| rels.iter().find(|r| r.kind.ends_with("/slide") && r.target == *t)) { l.push(e("p:sld").with("r:id", &r.id)); } }
        shows.push(e("p:custShow").with("name", &c.name).with("id", &c.id.to_string()).child(l));
    }
    put(&mut pres, &["p:custShowLst"], (!deck.customs.is_empty()).then_some(shows), &order);
    sections(&mut pres, deck, &slide_ids, &order);
    w.out.set_xml(&main, &pres);
    w.out.set_rels(&main, &rels);
    if let Some(p) = rels.iter().find(|r| r.kind.ends_with("/presProps")).map(|r| r.target.clone()) { if let Some(Ok(mut x)) = base.xml(&p) {
        let (was, old) = x.get("p:showPr").map(read::show).unwrap_or_default();
        // A show that is gone cannot be asked for. A range stays as it is when slides go, as in PowerPoint.
        let s = &Setup { custom: deck.setup.custom.filter(|c| deck.customs.iter().any(|d| d.id == *c)), ..deck.setup.clone() };
        if (was, &old) != (deck.loopshow, s) {
            let new = x.get("p:showPr").is_none();
            let y = child_mut(&mut x, "p:showPr", &["p:htmlPubPr", "p:webPr", "p:prnPr", "p:showPr", "p:clrMru", "p:extLst"]);
            if new { y.set("showNarration", "1"); }
            set_flag(y, "loop", was, deck.loopshow);
            for (k, a, b) in [("showAnimation", old.noanim, s.noanim), ("useTimings", old.notimes, s.notimes)] { if a != b { y.set(k, if b { "0" } else { "1" }); } }
            let order = ["p:present", "p:browse", "p:kiosk", "p:sldAll", "p:sldRg", "p:custShow", "p:penClr", "p:extLst"];
            if new || old.kind != s.kind { put(y, &order[..3], Some(e(&format!("p:{}", s.kind.as_deref().unwrap_or("present")))), &order); }
            let part = match (s.custom, s.from, s.to) { (Some(c), ..) => e("p:custShow").with("id", &c.to_string()), (_, Some(a), Some(b)) => e("p:sldRg").with("st", &a.to_string()).with("end", &b.to_string()), _ => e("p:sldAll") };
            if new || (old.custom, old.from, old.to) != (s.custom, s.from, s.to) { put(y, &order[3..6], Some(part), &order); }
            w.out.set_xml(&p, &x);
        }
    } }
    tidy(base, w.out, w.types)
}
fn free_id(rels: &[Rel]) -> String { (1..).map(|i| format!("rId{i}")).find(|i| rels.iter().all(|r| r.id != *i)).unwrap_or_default() }
fn sections(pres: &mut Xml, deck: &Deck, ids: &[(i64, String)], order: &[&str]) {
    let mut ext = pres.get("p:extLst").cloned().unwrap_or_else(|| e("p:extLst"));
    let old = ext.elements().find_map(|x| x.get("p14:sectionLst")).cloned();
    ext.children.retain(|c| !matches!(c, Node::Element(x) if x.get("p14:sectionLst").is_some()));
    if deck.slides.iter().any(|s| s.sec.is_some()) {
        let mut l = e("p14:sectionLst").with("xmlns:p14", NS_P14);
        let (mut cur, mut n): (Option<Xml>, usize) = (None, 0);
        for (s, (id, _)) in deck.slides.iter().zip(ids) {
            if s.sec.is_some() || cur.is_none() {
                if let Some(c) = cur.take() { l.push(c); }
                n += 1;
                let name = s.sec.clone().unwrap_or("Default Section".into());
                let guid = old.iter().flat_map(|o| o.elements()).find(|o| o.attr("name") == Some(&name)).and_then(|o| o.attr("id")).map_or_else(|| format!("{{5D3E7C1A-{:04X}-4B52-9A41-{:012X}}}", n, id), Into::into);
                cur = Some(e("p14:section").with("name", &name).with("id", &guid).child(e("p14:sldIdLst")));
            }
            if let Some(q) = cur.as_mut().and_then(|c| c.get_mut("p14:sldIdLst")) { q.push(e("p14:sldId").with("id", &id.to_string())); }
        }
        if let Some(c) = cur { l.push(c); }
        ext.children.insert(0, Node::Element(e("p:ext").with("uri", "{521415D9-36F7-43E2-AB2F-B90AF26B5E84}").child(l)));
    }
    let keep = !ext.children.is_empty();
    put(pres, &["p:extLst"], keep.then_some(ext), order);
}
fn reach(p: &Package) -> HashSet<String> {
    let (mut seen, mut todo) = (HashSet::new(), vec![String::new()]);
    while let Some(n) = todo.pop() { for r in p.rels(&n) { if !r.external && p.parts.contains_key(&r.target) && seen.insert(r.target.clone()) { todo.push(r.target); } } }
    seen
}
/// Drops what nothing points at any more (deleted slides, pictures inserted and removed again) and brings the content types up to date.
fn tidy(base: &Package, mut out: Package, types: Vec<(String, String)>) -> Result<Package, String> {
    let (before, now) = (reach(base), reach(&out));
    let gone: Vec<String> = out.parts.keys().filter(|k| !now.contains(*k) && (before.contains(*k) || k.starts_with("ppt/media/") || !base.parts.contains_key(*k)) && !k.contains("_rels/") && *k != "[Content_Types].xml").cloned().collect();
    for g in &gone { out.parts.remove(g); out.parts.remove(&rels_path(g)); }
    let name = "[Content_Types].xml";
    let mut x = out.xml(name).ok_or("This file has no list of contents.")??;
    let new: BTreeMap<String, String> = types.into_iter().map(|(p, t)| (format!("/{p}"), t)).collect();
    x.children.retain(|c| !matches!(c, Node::Element(o) if o.name == "Override" && o.attr("PartName").is_some_and(|p| new.contains_key(p) || gone.iter().any(|g| p.strip_prefix('/') == Some(g)))));
    for (p, t) in &new { if out.parts.contains_key(&p[1..]) { x.push(e("Override").with("PartName", p).with("ContentType", t)); } }
    if !x.all("Default").any(|d| d.attr("Extension").is_some_and(|v| v.eq_ignore_ascii_case("xlsx"))) && out.parts.keys().any(|k| k.ends_with(".xlsx")) { x.children.insert(0, Node::Element(e("Default").with("Extension", "xlsx").with("ContentType", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"))); }
    out.set_xml(name, &x);
    let _ = to_str;
    Ok(out)
}
