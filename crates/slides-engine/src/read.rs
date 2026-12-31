//! .pptx to model.
use crate::{chart, comments, model::*, smart, timing, NS_A, NS_P, NS_R, REL};
use ooxml::{Node, Package, Rel, Xml};
use std::collections::{BTreeMap, HashSet};

pub fn local(n: &str) -> &str { n.rsplit(':').next().unwrap_or(n) }
pub fn num(x: &Xml, k: &str) -> Option<N> { x.attr(k).and_then(|v| v.trim_end_matches('%').parse::<f64>().ok()).map(|v| N(if x.attr(k).is_some_and(|s| s.ends_with('%')) { v * 1000.0 } else { v } as i64)) }
pub fn flag(x: &Xml, k: &str) -> Option<bool> { x.attr(k).map(|v| matches!(v, "1" | "true" | "on")) }
fn on(x: &Xml, k: &str) -> bool { flag(x, k) == Some(true) }
fn text(x: &Xml, k: &str) -> Option<String> { x.attr(k).map(Into::into) }
pub fn to_str(x: &Xml) -> String { let s = String::from_utf8(x.to_bytes()).unwrap_or_default(); s.split_once("?>").map_or(s.clone(), |p| p.1.trim_start().into()) }
pub fn from_str(s: &str) -> Option<Xml> { Xml::parse(s.as_bytes()).ok() }

/// Relationship ids only mean something inside one part. While in the model they are replaced by what they point at,
/// so an element can be copied to another slide.
pub fn token(r: &Rel) -> String { format!("rel:{}|{}|{}", r.kind, if r.external { 'x' } else { 'i' }, r.target) }
pub fn untoken(s: &str) -> Option<Rel> {
    let mut p = s.strip_prefix("rel:")?.splitn(3, '|');
    let (kind, x, target) = (p.next()?, p.next()?, p.next()?);
    Some(Rel { id: String::new(), kind: kind.into(), target: target.into(), external: x == "x" })
}
pub fn tokenise(x: &mut Xml, rels: &[Rel], used: &mut HashSet<String>) {
    for (k, v) in &mut x.attrs { if k.starts_with("r:") { if let Some(r) = rels.iter().find(|r| r.id == *v) { used.insert(r.id.clone()); *v = token(r); } } }
    for c in x.elements_mut() { tokenise(c, rels, used); }
}
fn part_of(x: Option<&Xml>, k: &str) -> Option<String> { untoken(x?.attr(k)?).filter(|r| !r.external).map(|r| r.target) }

fn prefixes(x: &Xml, out: &mut HashSet<String>) {
    let mut add = |n: &str| if let Some((p, _)) = n.split_once(':') { out.insert(p.into()); };
    add(&x.name);
    for (k, v) in &x.attrs { add(k); if k == "Requires" { for p in v.split_whitespace() { add(&format!("{p}:")); } } }
    for c in x.elements() { prefixes(c, out); }
}
/// Copies the namespace declarations an element relies on from the root onto the element itself.
fn own_ns(x: &mut Xml, root: &Xml) {
    let mut used = HashSet::new();
    prefixes(x, &mut used);
    for (k, v) in &root.attrs { if let Some(p) = k.strip_prefix("xmlns:") { if !matches!(p, "a" | "r" | "p") && used.contains(p) && x.attr(k).is_none() { x.attrs.push((k.clone(), v.clone())); } } }
}

pub fn color(x: &Xml) -> Option<Color> {
    let c = match local(&x.name) {
        "srgbClr" => format!("#{}", x.attr("val")?.to_lowercase()),
        "schemeClr" => x.attr("val")?.into(),
        "sysClr" => format!("#{}", x.attr("lastClr").unwrap_or(if x.attr("val") == Some("window") { "ffffff" } else { "000000" }).to_lowercase()),
        "prstClr" => match x.attr("val")? { "white" => "#ffffff", "red" => "#ff0000", "green" => "#008000", "blue" => "#0000ff", "yellow" => "#ffff00", "gray" | "grey" => "#808080", "ltGray" | "lightGray" => "#d3d3d3", "dkGray" | "darkGray" => "#a9a9a9", "orange" => "#ffa500", _ => "#000000" }.into(),
        "scrgbClr" => { let f = |k| ((num(x, k).unwrap_or_default().0 as f64 / 1e5).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8; format!("#{:02x}{:02x}{:02x}", f("r"), f("g"), f("b")) }
        "hslClr" => {
            let (h, s, l) = (num(x, "hue")?.0 as f64 / 6e4, num(x, "sat")?.0 as f64 / 1e5, num(x, "lum")?.0 as f64 / 1e5);
            let f = |n: f64| { let k = (n + h / 30.0) % 12.0; ((l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8 };
            format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0))
        }
        _ => return None,
    };
    Some(Color { c, m: x.elements().map(|m| (local(&m.name).to_string(), num(m, "val").unwrap_or_default())).collect() })
}
pub fn color_in(x: &Xml) -> Option<Color> { x.elements().find_map(color) }

pub const FILLS: [&str; 6] = ["a:noFill", "a:solidFill", "a:gradFill", "a:blipFill", "a:pattFill", "a:grpFill"];
pub fn fill(x: &Xml) -> Option<Fill> {
    let f = x.elements().find(|e| FILLS.contains(&e.name.as_str()))?;
    let t = |t: &str| Fill { t: t.into(), ..Fill::default() };
    Some(match local(&f.name) {
        "noFill" => t("none"),
        "solidFill" => Fill { c: color_in(f), ..t("solid") },
        "gradFill" => Fill {
            stops: f.get("a:gsLst").map(|l| l.elements().filter_map(|g| Some(Stop { p: num(g, "pos")?, c: color_in(g)? })).collect()).unwrap_or_default(),
            ang: f.get("a:lin").and_then(|l| num(l, "ang")), path: f.get("a:path").and_then(|p| text(p, "path")), ..t("grad") },
        "blipFill" => Fill { media: part_of(f.get("a:blip"), "r:embed"), tile: f.get("a:tile").is_some(), alpha: f.at("a:blip/a:alphaModFix").and_then(|a| num(a, "amt")), ..t("pic") },
        "pattFill" => Fill { patt: text(f, "prst"), c: f.get("a:fgClr").and_then(color_in), bg: f.get("a:bgClr").and_then(color_in), ..t("patt") },
        _ => t("group"),
    })
}
pub fn line(x: &Xml) -> Line {
    let end = |n| x.get(n).map(|e| End { t: e.attr("type").unwrap_or("none").into(), w: text(e, "w"), l: text(e, "len") });
    Line { w: num(x, "w"), fill: fill(x), dash: x.get("a:prstDash").and_then(|d| text(d, "val")), head: end("a:headEnd"), tail: end("a:tailEnd") }
}
pub fn xf(x: &Xml) -> Option<Xf> {
    let (o, e) = (x.get("a:off")?, x.get("a:ext")?);
    Some(Xf { x: num(o, "x")?, y: num(o, "y")?, w: num(e, "cx")?, h: num(e, "cy")?, rot: num(x, "rot").unwrap_or_default(), fh: on(x, "flipH"), fv: on(x, "flipV") })
}
fn child_space(x: &Xml) -> Option<Xf> {
    let (o, e) = (x.get("a:chOff")?, x.get("a:chExt")?);
    Some(Xf { x: num(o, "x")?, y: num(o, "y")?, w: num(e, "cx")?, h: num(e, "cy")?, ..Xf::default() })
}

/// Works out the formulas of a freeform shape and turns its outline into SVG paths.
fn custom(g: &Xml, w: f64, h: f64) -> Vec<GPath> {
    let mut v: BTreeMap<String, f64> = [("w", w), ("h", h), ("l", 0.0), ("t", 0.0), ("r", w), ("b", h), ("hc", w / 2.0), ("vc", h / 2.0), ("ss", w.min(h)), ("ls", w.max(h)), ("cd2", 108e5), ("cd4", 54e5), ("cd8", 27e5), ("3cd4", 162e5)].map(|(k, v)| (k.into(), v)).into();
    for n in [2, 3, 4, 5, 6, 8, 10, 12, 32] { let n_ = n as f64; for (k, s) in [("wd", w), ("hd", h), ("ssd", w.min(h))] { v.insert(format!("{k}{n}"), s / n_); } }
    fn val(v: &BTreeMap<String, f64>, s: &str) -> f64 { v.get(s).copied().or_else(|| s.parse().ok()).unwrap_or(0.0) }
    let rad = |a: f64| a / 6e4 * std::f64::consts::PI / 180.0;
    for gd in ["a:avLst", "a:gdLst"].iter().filter_map(|n| g.get(n)).flat_map(|l| l.elements()) {
        let (Some(n), Some(f)) = (gd.attr("name"), gd.attr("fmla")) else { continue };
        let p: Vec<&str> = f.split_whitespace().collect();
        let a = |i: usize| p.get(i).map_or(0.0, |s| val(&v, s));
        let (x, y, z) = (a(1), a(2), a(3));
        let r = match p.first().copied().unwrap_or("") {
            "*/" => if z == 0.0 { 0.0 } else { x * y / z }, "+-" => x + y - z, "+/" => if z == 0.0 { 0.0 } else { (x + y) / z },
            "?:" => if x > 0.0 { y } else { z }, "abs" => x.abs(), "max" => x.max(y), "min" => x.min(y), "mod" => (x * x + y * y + z * z).sqrt(),
            "pin" => y.max(x).min(z), "sqrt" => x.max(0.0).sqrt(), "sin" => x * rad(y).sin(), "cos" => x * rad(y).cos(), "tan" => x * rad(y).tan(),
            "at2" => y.atan2(x).to_degrees() * 6e4, "cat2" => x * z.atan2(y).cos(), "sat2" => x * z.atan2(y).sin(), _ => x,
        };
        v.insert(n.into(), r);
    }
    let f = |n: f64| format!("{}", n.round() as i64);
    g.get("a:pathLst").into_iter().flat_map(|l| l.elements()).map(|p| {
        let (mut d, mut cur) = (String::new(), (0.0, 0.0));
        for c in p.elements() {
            let pts: Vec<(f64, f64)> = c.all("a:pt").map(|q| (val(&v, q.attr("x").unwrap_or("")), val(&v, q.attr("y").unwrap_or("")))).collect();
            let mut put = |k: &str| { d.push_str(k); for q in &pts { d.push_str(&format!("{} {} ", f(q.0), f(q.1))); } };
            match local(&c.name) {
                "moveTo" => put("M"), "lnTo" => put("L"), "cubicBezTo" => put("C"), "quadBezTo" => put("Q"), "close" => d.push('Z'),
                "arcTo" => {
                    let g = |k| val(&v, c.attr(k).unwrap_or(""));
                    let (rw, rh, st, sw) = (g("wR"), g("hR"), rad(g("stAng")), rad(g("swAng")));
                    let (cx, cy) = (cur.0 - rw * st.cos(), cur.1 - rh * st.sin());
                    // Two halves, because SVG cannot draw a whole ellipse as one arc.
                    for i in 1..=2 { let a = st + sw * i as f64 / 2.0; cur = (cx + rw * a.cos(), cy + rh * a.sin()); d.push_str(&format!("A{} {} 0 0 {} {} {} ", f(rw), f(rh), (sw > 0.0) as u8, f(cur.0), f(cur.1))); }
                }
                _ => {}
            }
            if let Some(q) = pts.last() { cur = *q; }
        }
        let size = |k, whole: f64| num(p, k).filter(|n| n.0 > 0).unwrap_or(N(whole as i64));
        GPath { w: size("w", w), h: size("h", h), d: d.trim_end().into(), nofill: p.attr("fill") == Some("none"), nostroke: flag(p, "stroke") == Some(false) }
    }).collect()
}
fn geom(sp: &Xml) -> Option<Geom> {
    if let Some(g) = sp.get("a:prstGeom") {
        let adj = g.get("a:avLst").map(|l| l.elements().filter_map(|a| Some((a.attr("name")?.into(), N(a.attr("fmla")?.strip_prefix("val ")?.trim().parse().ok()?)))).collect()).unwrap_or_default();
        return Some(Geom { name: g.attr("prst").unwrap_or("rect").into(), adj, paths: vec![] });
    }
    let g = sp.get("a:custGeom")?;
    let x = sp.get("a:xfrm").and_then(xf).unwrap_or_default();
    Some(Geom { name: "custom".into(), paths: custom(g, x.w.0 as f64, x.h.0 as f64), ..Geom::default() })
}
fn shadow(sp: &Xml) -> Option<Shadow> {
    let l = sp.get("a:effectLst")?;
    let s = l.get("a:outerShdw").or_else(|| l.get("a:innerShdw"))?;
    let n = |k| num(s, k).unwrap_or_default();
    Some(Shadow { c: color_in(s)?, blur: n("blurRad"), dist: n("dist"), dir: n("dir"), inner: s.name == "a:innerShdw" })
}

fn effects(sp: &Xml, e: &mut El) {
    e.shadow = shadow(sp);
    let Some(l) = sp.get("a:effectLst") else { return };
    e.glow = l.get("a:glow").and_then(|g| Some(Glow { c: color_in(g)?, r: num(g, "rad").unwrap_or_default() }));
    e.soft = l.get("a:softEdge").and_then(|s| num(s, "rad"));
    // Only the reflection right below the object is one the program can draw.
    e.reflect = l.get("a:reflection").filter(|r| num(r, "sy") == Some(N(-100000))).map(|r| { let n = |k| num(r, k).unwrap_or_default(); Reflect { a: num(r, "stA").unwrap_or(N(100000)), end: num(r, "endPos").unwrap_or(N(100000)), dist: n("dist"), blur: n("blurRad") } });
}

pub fn link(x: Option<&Xml>) -> Option<Link> {
    let l = x?;
    let act = l.attr("action").unwrap_or("");
    let kind = if let Some(j) = act.strip_prefix("ppaction://hlinkshowjump?jump=") { match j { "nextslide" => "next", "previousslide" => "prev", "firstslide" => "first", "lastslide" => "last", "endshow" => "end", _ => "other" } }
        else if act == "ppaction://hlinksldjump" { "slide" } else if act.is_empty() { "url" } else { "other" };
    Some(Link { kind: kind.into(), to: l.attr("r:id").and_then(untoken).map_or(String::new(), |r| r.target), tip: text(l, "tooltip") })
}
/// Keeps the original only when writing the model again would not give the same thing.
fn keep(x: &Xml, again: Xml) -> Option<String> { (*x != again).then(|| to_str(x)) }

pub fn rprops_bare(x: &Xml) -> RProps {
    RProps {
        sz: num(x, "sz"), b: flag(x, "b"), i: flag(x, "i"), u: text(x, "u"), s: text(x, "strike"), fill: fill(x), font: x.get("a:latin").and_then(|f| text(f, "typeface")),
        base: num(x, "baseline"), spc: num(x, "spc"), cap: text(x, "cap"), hl: x.get("a:highlight").and_then(color_in), link: link(x.get("a:hlinkClick")), raw: None,
    }
}
pub fn rprops(x: &Xml) -> RProps { let p = rprops_bare(x); RProps { raw: keep(x, crate::write::rprops(&p, &x.name)), ..p } }
pub fn pprops_bare(x: &Xml) -> PProps {
    let spc = |n| x.get(n).map(|s| Spc { pct: s.get("a:spcPct").and_then(|v| num(v, "val")), pts: s.get("a:spcPts").and_then(|v| num(v, "val")) });
    let b = |t: &str| Bullet { t: t.into(), font: x.get("a:buFont").and_then(|f| text(f, "typeface")), c: x.get("a:buClr").and_then(color_in), sz: x.get("a:buSzPct").and_then(|v| num(v, "val")), ..Bullet::default() };
    let bu = x.elements().find_map(|e| Some(match e.name.as_str() {
        "a:buNone" => Bullet { t: "none".into(), ..Bullet::default() }, "a:buChar" => Bullet { ch: text(e, "char"), ..b("char") },
        "a:buAutoNum" => Bullet { num: text(e, "type"), start: num(e, "startAt"), ..b("auto") }, "a:buBlip" => b("pic"), _ => return None,
    }));
    PProps { lvl: num(x, "lvl").unwrap_or_default(), al: text(x, "algn"), ml: num(x, "marL"), ind: num(x, "indent"), ls: spc("a:lnSpc"), sb: spc("a:spcBef"), sa: spc("a:spcAft"), bu, rtl: flag(x, "rtl"), def: x.get("a:defRPr").map(rprops), raw: None }
}
fn pprops(x: &Xml) -> PProps { let p = pprops_bare(x); PProps { raw: keep(x, crate::write::pprops(&p, &x.name)), ..p } }
/// The nine levels of a list style, with gaps left empty.
pub fn levels(x: Option<&Xml>) -> Vec<PProps> {
    let Some(x) = x else { return vec![] };
    let mut v: Vec<PProps> = (1..=9).map(|i| x.get(&format!("a:lvl{i}pPr")).map(pprops).unwrap_or_default()).collect();
    while v.last().is_some_and(|p| *p == PProps::default()) { v.pop(); }
    v
}
pub fn para(p: &Xml) -> Para {
    let mut out = Para::default();
    for e in p.elements() {
        let rp = || e.get("a:rPr").map(rprops).unwrap_or_default();
        match e.name.as_str() {
            "a:pPr" => out.p = pprops(e),
            "a:r" => out.runs.push(Run { t: e.get("a:t").map(Xml::content).unwrap_or_default().replace('\n', " "), p: rp(), ..Run::default() }),
            "a:br" => out.runs.push(Run { t: "\u{b}".into(), p: rp(), ..Run::default() }),
            "a:fld" => out.runs.push(Run { t: e.get("a:t").map(Xml::content).unwrap_or_default(), p: rp(), fld: Some(e.attr("type").unwrap_or("").into()), ..Run::default() }),
            "a:endParaRPr" => out.end = Some(rprops(e)),
            _ => out.runs.push(Run { t: e.elements().last().map(Xml::content).unwrap_or_default(), x: Some(to_str(e)), p: find(e, "a:rPr").map(rprops).unwrap_or_default(), ..Run::default() }),
        }
    }
    out
}
pub fn body(b: &Xml) -> Body {
    let fit = b.elements().find_map(|e| match e.name.as_str() { "a:noAutofit" => Some("none"), "a:normAutofit" => Some("shrink"), "a:spAutoFit" => Some("shape"), _ => None });
    let n = b.get("a:normAutofit");
    Body { anchor: text(b, "anchor"), ctr: flag(b, "anchorCtr"), l: num(b, "lIns"), t: num(b, "tIns"), r: num(b, "rIns"), b: num(b, "bIns"), wrap: text(b, "wrap"), fit: fit.map(Into::into),
        scale: n.and_then(|n| num(n, "fontScale")), red: n.and_then(|n| num(n, "lnSpcReduction")), vert: text(b, "vert"), cols: num(b, "numCol") }
}
pub fn text_body(x: &Xml) -> Text {
    Text { body: x.get("a:bodyPr").map(body).unwrap_or_default(), lst: levels(x.get("a:lstStyle")), paras: x.all("a:p").map(para).collect() }
}

fn table(t: &Xml) -> Table {
    let pr = t.get("a:tblPr");
    let f = |k| pr.is_some_and(|p| on(p, k));
    Table {
        cols: t.get("a:tblGrid").map(|g| g.all("a:gridCol").map(|c| num(c, "w").unwrap_or_default()).collect()).unwrap_or_default(),
        style: pr.and_then(|p| p.get("a:tableStyleId")).map(Xml::content), first: f("firstRow"), last: f("lastRow"), band: f("bandRow"), fcol: f("firstCol"), lcol: f("lastCol"), bcol: f("bandCol"),
        rows: t.all("a:tr").map(|r| Row {
            h: num(r, "h").unwrap_or_default(),
            cells: r.all("a:tc").map(|c| {
                let p = c.get("a:tcPr").cloned().unwrap_or_else(|| Xml::new("a:tcPr"));
                let ln = |n| p.get(n).map(line);
                Cell { text: c.get("a:txBody").map(text_body).unwrap_or_default(), cs: num(c, "gridSpan").unwrap_or_default(), rs: num(c, "rowSpan").unwrap_or_default(), hm: on(c, "hMerge"), vm: on(c, "vMerge"),
                    fill: fill(&p), l: ln("a:lnL"), r: ln("a:lnR"), t: ln("a:lnT"), b: ln("a:lnB"), anchor: text(&p, "anchor"), vert: text(&p, "vert"), ml: num(&p, "marL"), mr: num(&p, "marR"), mt: num(&p, "marT"), mb: num(&p, "marB"),
                    raw: (!p.attrs.is_empty() || !p.children.is_empty()).then(|| to_str(&p)) }
            }).collect(),
            raw: { let mut r = r.clone(); r.remove("a:tc"); (!r.children.is_empty()).then(|| to_str(&r)) },
        }).collect(),
    }
}
pub fn style(x: &Xml) -> Style {
    let r = |n: &str| x.get(n).map_or((N(0), None), |e| (num(e, "idx").unwrap_or_default(), color_in(e)));
    let ((fill, fillc), (line, linec)) = (r("a:fillRef"), r("a:lnRef"));
    Style { fill, fillc, line, linec, font: x.get("a:fontRef").and_then(|f| text(f, "idx")), fontc: x.get("a:fontRef").and_then(color_in) }
}

/// Where an element keeps its name and number: p:nvSpPr, p:nvPicPr and so on.
pub fn nv(x: &Xml) -> Option<&Xml> { x.elements().find(|e| e.name.starts_with("p:nv")) }
pub fn is_shape(n: &str) -> bool { matches!(n, "p:sp" | "p:cxnSp" | "p:pic" | "p:graphicFrame" | "p:grpSp" | "p:contentPart" | "mc:AlternateContent") }
pub fn find<'a>(x: &'a Xml, name: &str) -> Option<&'a Xml> { if x.name == name { return Some(x); } x.elements().find_map(|e| find(e, name)) }
/// The shape inside a version for newer programs, when it is there because of an equation.
pub fn math(x: &Xml) -> Option<&Xml> {
    if x.name != "mc:AlternateContent" { return None; }
    let mut l = x.get("mc:Choice").filter(|c| c.attr("Requires") == Some("a14"))?.elements().filter(|e| is_shape(&e.name));
    l.next().filter(|s| l.next().is_none() && matches!(s.name.as_str(), "p:sp" | "p:graphicFrame") && find(s, "a14:m").is_some())
}
pub fn el(x: &Xml, pkg: &Package) -> El {
    if let Some(s) = math(x) { return el(s, pkg); }
    let n = nv(x);
    let c = n.and_then(|n| n.get("p:cNvPr"));
    let mut e = El {
        id: c.and_then(|c| num(c, "id")).unwrap_or_default(), name: c.and_then(|c| c.attr("name")).unwrap_or("").into(), alt: c.and_then(|c| text(c, "descr")).filter(|s| !s.is_empty()), hidden: c.is_some_and(|c| on(c, "hidden")),
        link: link(c.and_then(|c| c.get("a:hlinkClick"))), ph: n.and_then(|n| n.at("p:nvPr/p:ph")).map(|p| Ph { t: p.attr("type").unwrap_or("obj").into(), idx: num(p, "idx"), sz: text(p, "sz"), orient: text(p, "orient") }), ..El::default()
    };
    let none = Xml::default();
    let sp = x.get("p:spPr").unwrap_or(&none);
    let shape = |e: &mut El| {
        e.xf = sp.get("a:xfrm").and_then(xf); e.geom = geom(sp); e.fill = fill(sp); e.line = sp.get("a:ln").map(line); effects(sp, e);
        e.style = x.get("p:style").map(style); e.text = x.get("p:txBody").map(text_body);
    };
    match x.name.as_str() {
        "p:sp" => { e.kind = "sp".into(); e.tb = n.and_then(|n| n.get("p:cNvSpPr")).is_some_and(|c| on(c, "txBox")); shape(&mut e); }
        "p:cxnSp" => {
            e.kind = "cxn".into(); shape(&mut e);
            let end = |k| n.and_then(|n| n.at("p:cNvCxnSpPr")).and_then(|c| c.get(k)).map(|c| vec![num(c, "id").unwrap_or_default(), num(c, "idx").unwrap_or_default()]).unwrap_or_default();
            e.st = end("a:stCxn"); e.en = end("a:endCxn");
        }
        "p:pic" => {
            e.kind = "pic".into(); shape(&mut e);
            let b = x.get("p:blipFill").unwrap_or(&none);
            let blip = b.get("a:blip").unwrap_or(&none);
            let crop = b.get("a:srcRect").map(|s| ["l", "t", "r", "b"].map(|k| num(s, k).unwrap_or_default()).to_vec()).filter(|c| c.iter().any(|n| n.0 != 0)).unwrap_or_default();
            let lum = |k| blip.get("a:lum").and_then(|l| num(l, k)).unwrap_or_default();
            let svg = blip.get("a:extLst").into_iter().flat_map(|l| l.elements()).find_map(|e| e.elements().find(|s| local(&s.name) == "svgBlip")).and_then(|s| part_of(Some(s), "r:embed"));
            e.pic = Some(Pic { media: part_of(Some(blip), "r:embed"), crop, bright: lum("bright"), contrast: lum("contrast"), alpha: blip.get("a:alphaModFix").and_then(|a| num(a, "amt")), gray: blip.get("a:grayscl").is_some(), svg,
                clear: blip.get("a:clrChange").filter(|c| c.get("a:clrTo").and_then(color_in).is_some_and(|c| c.m.contains(&("alpha".into(), N(0))))).and_then(|c| c.get("a:clrFrom")).and_then(color_in),
                duo: blip.get("a:duotone").map(|d| d.elements().filter_map(color).collect()).unwrap_or_default() });
            e.media = n.and_then(|n| n.get("p:nvPr")).and_then(|v| v.elements().find_map(|m| match local(&m.name) { k @ ("videoFile" | "audioFile") => Some(Media { kind: k[..5].into(), part: part_of(Some(m), "r:link").or_else(|| part_of(v.at("p:extLst/p:ext/p14:media"), "r:embed")) }), _ => None }));
        }
        "p:graphicFrame" => {
            e.kind = "other".into(); e.xf = x.get("p:xfrm").and_then(xf);
            let d = x.at("a:graphic/a:graphicData").unwrap_or(&none);
            if let Some(t) = d.get("a:tbl") { e.kind = "table".into(); e.table = Some(table(t)); }
            else if let Some(part) = part_of(d.get("c:chart"), "r:id") { if let Some(c) = chart::read(pkg, &part) { e.kind = "chart".into(); e.chart = Some(c); } }
        }
        "p:grpSp" => {
            e.kind = "group".into();
            if let Some(g) = x.get("p:grpSpPr") { let t = g.get("a:xfrm"); e.xf = t.and_then(xf); e.ch = t.and_then(child_space); e.fill = fill(g); }
            e.kids = els(x, pkg, x);
        }
        _ => {
            e.kind = "other".into();
            // Newer content comes with a version for older programs; that is the one that can be shown.
            let inner: Vec<El> = ["mc:Fallback", "mc:Choice"].iter().filter_map(|n| x.get(n)).flat_map(|b| b.elements().filter(|c| is_shape(&c.name)).map(|c| el(c, pkg)).collect::<Vec<_>>()).collect();
            if let Some(f) = inner.iter().rev().find(|k| k.xf.is_some()) { (e.id, e.name, e.alt, e.xf, e.ph) = (f.id, f.name.clone(), f.alt.clone(), f.xf.clone(), f.ph.clone()); }
            let fallback = x.get("mc:Fallback").is_some_and(|f| f.elements().any(|c| is_shape(&c.name)));
            e.kids = inner.into_iter().filter(|k| k.kind != "other" || !fallback).take(1).collect();
        }
    }
    e
}
/// The raw text of an element, without its children when it is a group: those keep their own.
fn els(tree: &Xml, pkg: &Package, root: &Xml) -> Vec<El> {
    tree.elements().filter(|e| is_shape(&e.name)).map(|x| {
        let mut x = x.clone();
        own_ns(&mut x, root);
        let mut e = el(&x, pkg);
        if e.kind == "group" { x.children.retain(|c| !matches!(c, Node::Element(e) if is_shape(&e.name))); }
        e.raw = Some(to_str(&x));
        e
    }).collect()
}

struct Page { root: Xml, els: Vec<El>, bg: Option<Fill>, map: BTreeMap<String, String>, rels: Vec<Leftover>, all: Vec<Rel> }
fn background(c: &Xml) -> Option<Fill> {
    let b = c.get("p:bg")?;
    b.get("p:bgPr").and_then(fill).or_else(|| b.get("p:bgRef").map(|r| Fill { t: "ref".into(), idx: num(r, "idx").unwrap_or_default(), c: color_in(r), ..Fill::default() }))
}
pub fn page_bg(root: &Xml) -> Option<Fill> { root.get("p:cSld").and_then(background) }
fn attrs(x: &Xml) -> BTreeMap<String, String> { x.attrs.iter().filter(|a| !a.0.starts_with("xmlns")).cloned().collect() }
fn page(pkg: &Package, part: &str) -> Result<Page, String> {
    let mut root = pkg.xml(part).ok_or_else(|| format!("This presentation is damaged: {part} is missing."))??;
    let (rels, mut used) = (pkg.rels(part), HashSet::new());
    tokenise(&mut root, &rels, &mut used);
    let none = Xml::default();
    let mut list = els(root.at("p:cSld/p:spTree").unwrap_or(&none), pkg, &root);
    diagrams(&mut list, pkg, &rels, &mut used);
    let bg = page_bg(&root);
    let map = root.at("p:clrMapOvr/a:overrideClrMapping").map(attrs).unwrap_or_default();
    if let Some(t) = root.get_mut("p:cSld").and_then(|c| c.get_mut("p:spTree")) { t.children.retain(|c| !matches!(c, Node::Element(e) if is_shape(&e.name))); }
    let left = rels.iter().filter(|r| !used.contains(&r.id)).map(|r| Leftover { kind: r.kind.clone(), target: r.target.clone(), ext: r.external }).collect();
    Ok(Page { root, els: list, bg, map, rels: left, all: rels })
}
fn diagrams(list: &mut [El], pkg: &Package, rels: &[Rel], used: &mut HashSet<String>) {
    for e in list {
        diagrams(&mut e.kids, pkg, rels, used);
        let Some(mut x) = e.raw.as_deref().filter(|r| e.kind == "other" && r.contains("dgm:relIds")).and_then(from_str) else { continue };
        smart::attach(&mut x, pkg, rels, used);
        let Some((s, kids)) = diagram(&x, pkg) else { continue };
        e.raw = Some(to_str(&x));
        (e.kind, e.smart, e.kids) = ("smart".into(), Some(s), kids);
        e.ch = e.xf.as_ref().map(|x| Xf { w: x.w, h: x.h, ..Xf::default() });
    }
}
pub fn diagram(x: &Xml, pkg: &Package) -> Option<(Smart, Vec<El>)> { Some((smart::read(&pkg.xml(&smart::part(x, "r:dm")?)?.ok()?)?, smart::part(x, "r:draw").and_then(|p| smart::drawing(pkg, &p)).unwrap_or_default())) }
fn leftover(rels: &mut Vec<Leftover>, kind: &str) -> Option<String> { let i = rels.iter().position(|r| r.kind.ends_with(kind) && !r.ext)?; Some(rels.remove(i).target) }

pub fn theme(pkg: &Package, part: &str) -> Theme {
    let mut x = pkg.xml(part).and_then(Result::ok).unwrap_or_default();
    tokenise(&mut x, &pkg.rels(part), &mut HashSet::new());
    let name = x.attr("name").unwrap_or("").to_string();
    let e = x.get("a:themeElements").cloned().unwrap_or_default();
    let font = |k: &str| e.at(&format!("a:fontScheme/{k}/a:latin")).and_then(|f| f.attr("typeface")).unwrap_or("Calibri").to_string();
    let wrap = |f: &Xml| fill(&Xml::new("x").child(f.clone()));
    let list = |k: &str| e.at(&format!("a:fmtScheme/{k}")).map(|l| l.elements().filter_map(wrap).collect()).unwrap_or_default();
    Theme { id: part.into(), name, colors: e.get("a:clrScheme").map(|c| c.elements().filter_map(|c| Some((local(&c.name).into(), color_in(c)?.c))).collect()).unwrap_or_default(),
        major: font("a:majorFont"), minor: font("a:minorFont"), fills: list("a:fillStyleLst"), bgs: list("a:bgFillStyleLst"), lines: e.at("a:fmtScheme/a:lnStyleLst").map(|l| l.elements().map(line).collect()).unwrap_or_default() }
}
fn table_styles(pkg: &Package, main: &str) -> BTreeMap<String, BTreeMap<String, TPart>> {
    let Some(x) = pkg.rels(main).iter().find(|r| r.kind.ends_with("/tableStyles")).and_then(|r| pkg.xml(&r.target)).and_then(Result::ok) else { return BTreeMap::new() };
    x.all("a:tblStyle").filter_map(|s| Some((s.attr("styleId")?.to_string(), s.elements().map(|p| {
        let (tx, tc) = (p.get("a:tcTxStyle"), p.get("a:tcStyle"));
        let r = tc.and_then(|t| t.get("a:fillRef")).and_then(|r| Some(Fill { t: "solid".into(), c: color_in(r), ..Fill::default() }));
        let lines = tc.and_then(|t| t.get("a:tcBdr")).map(|b| b.elements().filter_map(|s| Some((local(&s.name).to_string(), s.get("a:ln").map(line).or_else(|| s.get("a:lnRef").map(|l| Line { w: Some(N(12700)), fill: Some(Fill { t: if l.attr("idx") == Some("0") { "none" } else { "solid" }.into(), c: color_in(l), ..Fill::default() }), ..Line::default() }))?))).collect()).unwrap_or_default();
        (local(&p.name).to_string(), TPart { fill: tc.and_then(|t| t.get("a:fill")).and_then(fill).or(r), c: tx.and_then(color_in), b: tx.and_then(|t| flag(t, "b").or_else(|| t.attr("b").map(|b| b == "on"))), lines })
    }).collect()))).collect()
}
pub fn main_part(pkg: &Package) -> Result<String, String> {
    pkg.rels("").into_iter().find(|r| r.kind.ends_with("/officeDocument")).map(|r| r.target).filter(|t| pkg.parts.contains_key(t)).ok_or_else(|| "This file is not a presentation.".into())
}

/// Whether the show repeats, and the rest of its settings.
pub fn show(s: &Xml) -> (bool, Setup) {
    let r = s.get("p:sldRg");
    (on(s, "loop"), Setup { kind: ["browse", "kiosk"].into_iter().find(|k| s.get(&format!("p:{k}")).is_some()).map(Into::into), noanim: flag(s, "showAnimation") == Some(false), notimes: flag(s, "useTimings") == Some(false), from: r.and_then(|r| num(r, "st")), to: r.and_then(|r| num(r, "end")), custom: s.get("p:custShow").and_then(|c| num(c, "id")) })
}
pub fn open(pkg: &Package) -> Result<Deck, String> {
    let main = main_part(pkg)?;
    let p = pkg.xml(&main).ok_or("This file is not a presentation.")??;
    if p.name != "p:presentation" || p.attr("xmlns:p").is_some_and(|n| n != NS_P) { return Err("This file is not a presentation Slidewell can open. If it was saved as Strict Open XML, save it again as a normal PowerPoint presentation.".into()); }
    let _ = (NS_A, NS_R);
    let rels = pkg.rels(&main);
    let target = |x: &Xml| x.attr("r:id").and_then(|id| rels.iter().find(|r| r.id == id)).map(|r| r.target.clone());
    let mut deck = Deck { w: p.get("p:sldSz").and_then(|s| num(s, "cx")).unwrap_or(N(12192000)), h: p.get("p:sldSz").and_then(|s| num(s, "cy")).unwrap_or(N(6858000)), first: num(&p, "firstSlideNum"), dflt: levels(p.get("p:defaultTextStyle")), tstyles: table_styles(pkg, &main), ..Deck::default() };
    if let Some(s) = rels.iter().find(|r| r.kind.ends_with("/presProps")).and_then(|r| pkg.xml(&r.target)).and_then(Result::ok).and_then(|x| x.get("p:showPr").cloned()) { (deck.loopshow, deck.setup) = show(&s); }
    for c in p.get("p:custShowLst").into_iter().flat_map(|l| l.elements()) { deck.customs.push(Custom { id: num(c, "id").unwrap_or_default(), name: c.attr("name").unwrap_or("").into(), slides: c.get("p:sldLst").into_iter().flat_map(|l| l.elements()).filter_map(target).collect() }); }
    for id in p.get("p:sldMasterIdLst").into_iter().flat_map(|l| l.elements()) {
        let Some(part) = target(id) else { continue };
        let mut g = page(pkg, &part)?;
        let th = leftover(&mut g.rels, "/theme").map(|t| theme(pkg, &t)).unwrap_or_default();
        let mut layouts = vec![];
        for l in g.root.get("p:sldLayoutIdLst").into_iter().flat_map(|l| l.elements()) {
            let Some(lp) = l.attr("r:id").and_then(untoken).map(|r| r.target) else { continue };
            let mut y = page(pkg, &lp)?;
            leftover(&mut y.rels, "/slideMaster");
            layouts.push(Layout { id: lp, name: y.root.get("p:cSld").and_then(|c| c.attr("name")).unwrap_or("Layout").into(), t: y.root.attr("type").unwrap_or("cust").into(), els: y.els, bg: y.bg, nomaster: flag(&y.root, "showMasterSp") == Some(false), map: y.map, rels: y.rels, raw: Some(to_str(&y.root)) });
        }
        g.rels.retain(|r| !r.kind.ends_with("/slideLayout"));
        let st = |k: &str| levels(g.root.at(&format!("p:txStyles/{k}")));
        deck.masters.push(Master { title: st("p:titleStyle"), body: st("p:bodyStyle"), other: st("p:otherStyle"), map: g.root.get("p:clrMap").map(attrs).unwrap_or_default(), id: part, els: g.els, bg: g.bg, layouts, theme: th, rels: g.rels, raw: Some(to_str(&g.root)) });
    }
    if deck.masters.is_empty() { return Err("This presentation is damaged: it has no slide master.".into()); }
    let mut secs: BTreeMap<i64, String> = BTreeMap::new();
    for s in p.get("p:extLst").into_iter().flat_map(|l| l.elements()).filter_map(|e| e.get("p14:sectionLst")).flat_map(|l| l.elements()) {
        if let Some(id) = s.get("p14:sldIdLst").and_then(|l| l.elements().next()).and_then(|s| num(s, "id")) { secs.insert(id.0, s.attr("name").unwrap_or("Section").into()); }
    }
    for id in p.get("p:sldIdLst").into_iter().flat_map(|l| l.elements()) {
        let Some(part) = target(id) else { continue };
        let mut g = page(pkg, &part)?;
        let layout = leftover(&mut g.rels, "/slideLayout").unwrap_or_else(|| deck.masters[0].layouts.first().map(|l| l.id.clone()).unwrap_or_default());
        let notespart = leftover(&mut g.rels, "/notesSlide").filter(|n| pkg.parts.contains_key(n));
        let notes = notespart.as_ref().and_then(|n| pkg.xml(n)).and_then(Result::ok).and_then(|mut n| { tokenise(&mut n, &pkg.rels(notespart.as_deref().unwrap_or("")), &mut HashSet::new()); n.at("p:cSld/p:spTree")?.elements().find(|e| nv(e).and_then(|n| n.at("p:nvPr/p:ph")).is_some_and(|p| p.attr("type") == Some("body")))?.get("p:txBody").map(text_body) });
        let mut talk = vec![]; while let Some(c) = leftover(&mut g.rels, "/comments") { talk.push(c); }
        let sid = num(id, "id").unwrap_or_default();
        let _ = &g.all;
        deck.slides.push(Slide { id: part, sid, layout, hidden: flag(&g.root, "show") == Some(false), els: g.els, bg: g.bg, nomaster: flag(&g.root, "showMasterSp") == Some(false), map: g.map, trans: timing::read_trans(&g.root), anims: timing::read(&g.root), notes, notespart, comments: comments::read(pkg, &main, &talk), sec: secs.get(&sid.0).cloned(), rels: g.rels, raw: Some(to_str(&g.root)) });
    }
    let _ = REL;
    Ok(deck)
}
