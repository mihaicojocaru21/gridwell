//! Transitions and animations, in PowerPoint's own form.
use crate::{effects::STEPS, model::*, read::{flag, from_str, local, num, to_str}, write::put, NS_MC, NS_P14};
use ooxml::{Node, Xml};

const SLD: [&str; 6] = ["p:cSld", "p:clrMapOvr", "p:transition", "mc:AlternateContent", "p:timing", "p:extLst"];
const NS_159: &str = "http://schemas.microsoft.com/office/powerpoint/2015/09/main";
fn e(n: &str) -> Xml { Xml::new(n) }
/// Transitions of every version, those of PowerPoint 2010, and those of 2013, which are written by name.
const OLD: [&str; 19] = ["fade", "push", "wipe", "cover", "zoom", "cut", "pull", "split", "circle", "wheel", "blinds", "randomBar", "dissolve", "checker", "comb", "diamond", "plus", "wedge", "random"];
const NEW: [&str; 11] = ["reveal", "flash", "doors", "window", "flip", "prism", "gallery", "conveyor", "pan", "flythrough", "ferris"];
const CURL: [&str; 2] = ["fallOver", "pageCurlDouble"];
const NS_P15: &str = "http://schemas.microsoft.com/office/powerpoint/2012/main";
fn find_trans(root: &Xml) -> Option<&Xml> { root.get("p:transition").or_else(|| root.all("mc:AlternateContent").find_map(|a| a.elements().find_map(|c| c.get("p:transition")))) }

pub fn read_trans(root: &Xml) -> Option<Trans> {
    let t = find_trans(root)?;
    let k = t.elements().find(|c| !matches!(c.name.as_str(), "p:sndAc" | "p:extLst"));
    let name = k.map_or("none", |k| local(&k.name));
    let at = |n: &str| k.and_then(|k| k.attr(n));
    let name = if name == "prstTrans" { at("prst").unwrap_or("other") } else { name };
    // An effect with settings that have no place in the model is kept as it is.
    let odd = ["pattern", "isContent", "isInverted", "hasBounce", "invY"].iter().any(|n| at(n).is_some()) || name == "reveal" && at("thruBlk").is_some();
    let kind = if name == "none" || !odd && (OLD.contains(&name) || NEW.contains(&name) || CURL.contains(&name) || name == "morph") { name } else { "other" };
    let dir = match kind {
        "morph" => at("option").filter(|o| *o != "byObject"),
        "fade" | "cut" => at("thruBlk").filter(|v| matches!(*v, "1" | "true")).map(|_| "black"),
        "wheel" => Some(at("spokes").unwrap_or("4")).filter(|v| *v != "1"),
        "split" => Some(match (at("orient").unwrap_or("horz"), at("dir").unwrap_or("out")) { ("vert", d) => d, (_, "in") => "hin", _ => "hout" }),
        k if CURL.contains(&k) => at("invX").map(|_| "r"),
        _ => at("dir"),
    };
    let dur = num(t, "p14:dur").unwrap_or(N(match t.attr("spd") { Some("slow") => 1000, Some("med") => 700, _ => 500 }));
    Some(Trans { kind: kind.into(), dir: dir.map(Into::into), dur, noclick: flag(t, "advClick") == Some(false), after: num(t, "advTm") })
}
fn speed(t: &Trans) -> &'static str { if t.dur.0 >= 1000 { "slow" } else if t.dur.0 >= 600 { "med" } else { "fast" } }
fn t_kind(t: &Option<Trans>) -> &str { t.as_ref().map_or("", |t| &t.kind) }
pub fn write_trans(root: &mut Xml, new: &Option<Trans>) {
    let old = read_trans(root);
    if old == *new { return; }
    if let (Some(o), Some(t)) = (&old, new) { if (&o.kind, &o.dir) == (&t.kind, &t.dir) {
        // Only the timing changed: the effect, its sound and the version for older programs stay.
        fn time(x: &mut Xml, o: &Trans, t: &Trans) {
            if x.name == "p:transition" {
                if o.dur != t.dur { x.set("spd", speed(t)); if x.attr("p14:dur").is_some() { x.set("p14:dur", &t.dur.to_string()); } }
                if t.noclick { x.set("advClick", "0") } else { x.unset("advClick") }
                match t.after { Some(a) => x.set("advTm", &a.to_string()), None => x.unset("advTm") }
            }
            for c in x.elements_mut() { time(c, o, t); }
        }
        let exact = o.dur == t.dur || find_trans(root).is_some_and(|x| x.attr("p14:dur").is_some());
        if exact { for x in root.elements_mut().filter(|x| matches!(x.name.as_str(), "p:transition" | "mc:AlternateContent")) { time(x, o, t); } return; }
    } }
    let morph = t_kind(new) == "morph";
    let base = find_trans(root).cloned();
    root.children.retain(|c| !matches!(c, Node::Element(x) if x.name == "p:transition" || (x.name == "mc:AlternateContent" && x.elements().any(|c| c.get("p:transition").is_some()))));
    let Some(t) = new else { return };
    let (newer, named) = (NEW.contains(&t.kind.as_str()), CURL.contains(&t.kind.as_str()));
    let make = |dur: bool, full: bool| {
        let mut x = e("p:transition").with("spd", speed(t));
        if dur { x.set("p14:dur", &t.dur.to_string()); }
        if t.noclick { x.set("advClick", "0"); }
        if let Some(a) = t.after { x.set("advTm", &a.to_string()); }
        match t.kind.as_str() {
            "none" => {}
            // Only the timing of an effect the app does not know was changed: keep the effect.
            "other" => if let Some(b) = &base { x.children = b.children.clone(); },
            "morph" if full => x.push(e("p159:morph").with("option", t.dir.as_deref().unwrap_or("byObject"))),
            _ if morph || !full && (newer || named) => x.push(e("p:fade")),
            k if named => { let mut y = e("p15:prstTrans").with("prst", k); if t.dir.as_deref() == Some("r") { y.set("invX", "1"); } x.push(y); }
            k => {
                let mut y = e(&format!("{}:{k}", if newer { "p14" } else { "p" }));
                match (k, t.dir.as_deref()) {
                    ("split", d) => { let d = d.unwrap_or("out"); y.set("orient", if d.starts_with('h') { "horz" } else { "vert" }); y.set("dir", d.trim_start_matches('h')); }
                    ("wheel", d) => y.set("spokes", d.unwrap_or("1")),
                    ("fade" | "cut", d) => if d == Some("black") { y.set("thruBlk", "1"); },
                    (_, Some(d)) => y.set("dir", d),
                    _ => {}
                }
                x.push(y);
            }
        }
        if t.kind != "other" { if let Some(s) = base.as_ref().and_then(|b| b.get("p:sndAc")) { x.push(s.clone()); } }
        x
    };
    let ac = e("mc:AlternateContent").with("xmlns:mc", NS_MC)
        .child(e("mc:Choice").with(if morph { "xmlns:p159" } else if named { "xmlns:p15" } else { "xmlns:p14" }, if morph { NS_159 } else if named { NS_P15 } else { NS_P14 }).with("Requires", if morph { "p159" } else if named { "p15" } else { "p14" }).child(if morph || named { make(true, true).with("xmlns:p14", NS_P14) } else { make(true, true) }))
        .child(e("mc:Fallback").child(make(false, false)));
    put(root, &["p:transition"], Some(ac), &["p:cSld", "p:clrMapOvr", "p:transition", "p:timing", "p:extLst"]);
}

/// Effects by PowerPoint's number.
const FX: [(&str, &str, i64); 81] = [("entr", "appear", 1), ("entr", "fly", 2), ("entr", "fade", 10), ("entr", "wipe", 22), ("entr", "zoom", 23), ("exit", "appear", 1), ("exit", "fly", 2), ("exit", "fade", 10), ("exit", "wipe", 22), ("exit", "zoom", 23), ("emph", "grow", 6), ("emph", "spin", 8), ("emph", "pulse", 26),
    ("entr", "blinds", 3), ("entr", "circle", 6), ("entr", "split", 16), ("entr", "wheel", 21), ("entr", "turn", 31), ("entr", "float", 42), ("exit", "blinds", 3), ("exit", "circle", 6), ("exit", "split", 16), ("exit", "wheel", 21), ("exit", "turn", 31), ("exit", "float", 42),
    ("emph", "clear", 9), ("emph", "teeter", 32), ("emph", "blink", 35), ("path", "line", 42), ("path", "line", 35), ("path", "line", 63), ("path", "line", 64), ("path", "circle", 1), ("path", "draw", 0),
    ("entr", "randombar", 14), ("entr", "bounce", 26), ("entr", "swivel", 19), ("entr", "dissolve", 9), ("entr", "checker", 5), ("entr", "wedge", 20), ("entr", "peek", 12), ("entr", "box", 4), ("entr", "diamond", 8), ("entr", "plus", 13), ("entr", "float", 47),
    ("exit", "randombar", 14), ("exit", "bounce", 26), ("exit", "swivel", 19), ("exit", "dissolve", 9), ("exit", "checker", 5), ("exit", "wedge", 20), ("exit", "peek", 12), ("exit", "box", 4), ("exit", "diamond", 8), ("exit", "plus", 13), ("exit", "float", 47),
    ("emph", "fillcolor", 1), ("emph", "fontcolor", 3), ("emph", "linecolor", 7), ("emph", "objcolor", 19), ("emph", "complement", 21), ("emph", "darken", 24), ("emph", "desaturate", 25), ("emph", "colorpulse", 27), ("emph", "lighten", 30),
    ("path", "line", 49), ("path", "line", 56), ("path", "arc", 37), ("path", "turn", 36), ("path", "arc", 44), ("path", "arc", 51), ("path", "arc", 58), ("path", "turn", 43), ("path", "turn", 50), ("path", "turn", 57), ("path", "triangle", 13), ("path", "diamond", 3), ("path", "star", 5), ("path", "heart", 9), ("path", "wave", 40), ("path", "zigzag", 38)];
/// Motions that go several ways have a number for each.
const WAYS: [(&str, &str, i64); 14] = [("line", "d", 42), ("line", "l", 35), ("line", "r", 63), ("line", "u", 64), ("line", "rd", 49), ("line", "ru", 56), ("arc", "d", 37), ("arc", "u", 44), ("arc", "l", 51), ("arc", "r", 58), ("turn", "d", 36), ("turn", "ru", 43), ("turn", "r", 50), ("turn", "u", 57)];
/// The options of effects by PowerPoint's number. The first of each is the one used when there is none.
const OPTIONS: [(&str, &[(&str, i64)]); 14] = [
    ("fly", &[("d", 4), ("u", 1), ("r", 2), ("l", 8), ("ru", 3), ("rd", 6), ("lu", 9), ("ld", 12)]), ("wipe", &[("d", 4), ("u", 1), ("r", 2), ("l", 8)]), ("peek", &[("d", 4), ("u", 1), ("r", 2), ("l", 8)]),
    ("blinds", &[("", 10), ("v", 5)]), ("randombar", &[("", 10), ("v", 5)]), ("checker", &[("", 10), ("v", 5)]), ("split", &[("", 37), ("in", 21), ("hout", 42), ("hin", 26)]), ("wheel", &[("", 1), ("2", 2), ("3", 3), ("4", 4), ("8", 8)]),
    ("circle", &[("", 32), ("in", 16)]), ("box", &[("", 32), ("in", 16)]), ("diamond", &[("", 32), ("in", 16)]), ("plus", &[("", 32), ("in", 16)]), ("swivel", &[("", 10)]), ("fillcolor", &[("", 2)])];
fn find<'a>(x: &'a Xml, f: &dyn Fn(&Xml) -> bool) -> Option<&'a Xml> { if f(x) { return Some(x); } x.elements().find_map(|c| find(c, f)) }
fn main_seq(root: &Xml) -> Option<&Xml> { find(root.get("p:timing")?, &|x| x.name == "p:cTn" && x.attr("nodeType") == Some("mainSeq")) }
fn effects<'a>(x: &'a Xml, out: &mut Vec<&'a Xml>) { for c in x.elements() { if c.name == "p:par" && c.get("p:cTn").is_some_and(|t| t.attr("presetClass").is_some() || t.attr("nodeType").is_some_and(|n| n.ends_with("Effect"))) { out.push(c); } else { effects(c, out); } } }

pub fn read(root: &Xml) -> Vec<Anim> {
    let (Some(m), mut list) = (main_seq(root), vec![]) else { return vec![] };
    effects(m, &mut list);
    list.into_iter().filter_map(|p| {
        let t = p.get("p:cTn")?;
        let target = find(p, &|x| x.name == "p:spTgt")?;
        let id = num(t, "presetID").unwrap_or_default().0;
        let class = t.attr("presetClass").unwrap_or("other");
        let known = FX.iter().find(|f| f.0 == class && f.2 == id);
        let sub = num(t, "presetSubtype").unwrap_or_default().0;
        fn longest(x: &Xml) -> i64 { x.elements().map(longest).max().unwrap_or(0).max(if x.name == "p:cTn" && x.attr("presetID").is_none() { num(x, "dur").map_or(0, |d| d.0 * if flag(x, "autoRev") == Some(true) { 2 } else { 1 } + x.get("p:stCondLst").and_then(|c| c.get("p:cond")).and_then(|c| num(c, "delay")).map_or(0, |d| d.0)) } else { 0 }) }
        let on = match t.attr("nodeType").unwrap_or("") { "withEffect" => "with", "afterEffect" => "after", _ => "click" };
        let r = target.at("p:txEl/p:pRg");
        Some(Anim { el: num(target, "spid")?, para: r.and_then(|r| num(r, "st")), cls: class.into(), fx: known.map_or("other", |f| f.1).into(), dir: known.and_then(|f| if class == "path" { WAYS.iter().find(|w| w.0 == f.1 && w.2 == id).map(|w| w.1) } else if f.1 == "float" { (id == 47).then_some("d") } else { OPTIONS.iter().find(|o| o.0 == f.1).and_then(|o| o.1.iter().find(|d| d.1 == sub)).map(|d| d.0) }).filter(|d| !d.is_empty()).map(Into::into),
            c: known.filter(|_| class == "emph").and_then(|_| find(p, &|x| x.name == "p:animClr")).and_then(|c| c.get("p:to")).and_then(crate::read::color_in),
            amt: match known.map_or("", |f| f.1) { "grow" => find(p, &|x| x.name == "p:animScale").and_then(|s| s.get("p:by")).and_then(|b| num(b, "x")).map(|n| N(n.0 / 1000)).filter(|n| n.0 != 150), "spin" => find(p, &|x| x.name == "p:animRot").and_then(|s| num(s, "by")).map(|n| N(n.0 / 60000)).filter(|n| n.0 != 360), _ => None },
            on: on.into(), delay: t.get("p:stCondLst").and_then(|c| c.get("p:cond")).and_then(|c| num(c, "delay")).unwrap_or_default(), dur: N(if known.is_some_and(|f| matches!(f.1, "appear" | "clear")) { 0 } else { longest(p) }), path: find(p, &|x| x.name == "p:animMotion").and_then(|m| m.attr("path")).map(Into::into), raw: Some(to_str(p)) })
    }).collect()
}

struct Ids(i64);
impl Ids {
    fn ctn(&mut self) -> Xml { self.0 += 1; e("p:cTn").with("id", &self.0.to_string()) }
    fn number(&mut self, x: &mut Xml) { if x.name == "p:cTn" { self.0 += 1; x.set("id", &self.0.to_string()); } for c in x.elements_mut() { self.number(c); } }
}
fn cond(d: &str) -> Xml { e("p:stCondLst").child(e("p:cond").with("delay", d)) }
fn target(a: &Anim) -> Xml {
    let mut s = e("p:spTgt").with("spid", &a.el.to_string());
    if let Some(p) = a.para { s.push(e("p:txEl").child(e("p:pRg").with("st", &p.to_string()).with("end", &p.to_string()))); }
    e("p:tgtEl").child(s)
}
fn aim(x: &mut Xml, a: &Anim) { if x.name == "p:spTgt" { x.set("spid", &a.el.to_string()); } for c in x.elements_mut() { aim(c, a); } }
/// The steps of an effect from PowerPoint's own, stretched to the wanted length.
fn steps(a: &Anim, filter: Option<(&str, &str)>, i: &mut Ids) -> Option<(Xml, &'static str)> {
    let s = STEPS.iter().find(|s| s.0 == a.cls && s.1 == a.fx)?;
    let text = filter.map_or(s.4.to_string(), |(from, to)| s.4.replace(from, to));
    let mut x = from_str(&text)?;
    fn fit(x: &mut Xml, a: &Anim, base: i64) {
        let by = |v: i64| (v * a.dur.0.max(1) + base / 2) / base;
        if x.name == "p:cTn" { if let Some(d) = num(x, "dur").filter(|d| d.0 > 1) { x.set("dur", &by(d.0).max(1).to_string()); } }
        if x.name == "p:cond" { if let Some(d) = num(x, "delay").filter(|d| d.0 > 0) { x.set("delay", &(if d.0 == base - 1 { (a.dur.0 - 1).max(0) } else { by(d.0) }).to_string()); } }
        if let (true, Some(c)) = (x.name == "p:to" && x.get("a:schemeClr").is_some(), &a.c) { *x = e("p:to").child(crate::write::color(c)); }
        if let (true, Some(p)) = (x.name == "p:spTgt", a.para) { x.push(e("p:txEl").child(e("p:pRg").with("st", &p.to_string()).with("end", &p.to_string()))); }
        for c in x.elements_mut() { fit(c, a, base); }
    }
    fit(&mut x, a, s.2);
    aim(&mut x, a);
    i.number(&mut x);
    Some((x, s.3))
}
fn effect(a: &Anim, grp: Option<usize>, i: &mut Ids) -> Xml {
    let node = match a.on.as_str() { "with" => "withEffect", "after" => "afterEffect", _ => "clickEffect" };
    // An effect that was only moved or retimed keeps its own steps.
    if let Some(mut x) = a.raw.as_deref().and_then(from_str) {
        let was = { let r = e("p:sld").child(e("p:timing").child(e("p:cTn").with("nodeType", "mainSeq").child(x.clone()))); read(&r).pop() };
        if let Some(w) = was.filter(|w| (&w.fx, &w.cls, &w.dir, &w.path, w.dur, &w.c, w.amt) == (&a.fx, &a.cls, &a.dir, &a.path, a.dur, &a.c, a.amt) || a.fx == "other") {
            i.number(&mut x);
            if let Some(t) = x.get_mut("p:cTn") { match grp { Some(g) => t.set("grpId", &g.to_string()), None => t.unset("grpId") } t.set("nodeType", node); if w.delay != a.delay { put(t, &["p:stCondLst"], Some(cond(&a.delay.to_string())), &["p:stCondLst", "p:endCondLst", "p:endSync", "p:iterate", "p:childTnLst"]); } }
            aim(&mut x, a);
            return x;
        }
    }
    let way = a.dir.as_deref();
    let id = if a.cls == "path" && WAYS.iter().any(|w| w.0 == a.fx) { WAYS.iter().find(|w| w.0 == a.fx && Some(w.1) == way).map_or(0, |w| w.2) } else if a.fx == "float" && way == Some("d") { 47 } else { FX.iter().find(|f| f.0 == a.cls && f.1 == a.fx).map_or(1, |f| f.2) };
    let sub = match a.fx.as_str() { _ if a.cls == "path" => 0, "zoom" => if a.cls == "exit" { 32 } else { 16 }, "fontcolor" | "linecolor" => 2, f => OPTIONS.iter().find(|o| o.0 == f).map_or(0, |o| o.1.iter().find(|d| Some(d.0) == way).unwrap_or(&o.1[0]).1) };
    let mut outer = i.ctn().with("presetID", &id.to_string()).with("presetClass", &a.cls).with("presetSubtype", &sub.to_string()).with("fill", "hold").with("nodeType", node);
    if let Some(g) = grp { outer.set("grpId", &g.to_string()); }
    let outer = outer.child(cond(&a.delay.to_string()));
    let upright = match (a.fx.as_str(), way) { ("randombar", Some("v")) => Some(("(horizontal)", "(vertical)")), ("checker", Some("v")) => Some(("(across)", "(down)")), _ => None };
    if let Some((kids, fill)) = steps(a, upright, i) { return e("p:par").child(outer.with("fill", fill).child(kids)); }
    let dur = a.dur.0.max(1).to_string();
    let bhvr = |t: Xml, attrs: &[&str]| { let mut b = e("p:cBhvr").child(t).child(target(a)); if !attrs.is_empty() { let mut l = e("p:attrNameLst"); for n in attrs { l.push(e("p:attrName").text(n)); } b.push(l); } b };
    let mut kids = e("p:childTnLst");
    let exit = a.cls == "exit";
    let show = |i: &mut Ids, at: &str| e("p:set").child(bhvr(i.ctn().with("dur", "1").with("fill", "hold").child(cond(at)), &["style.visibility"])).child(e("p:to").child(e("p:strVal").with("val", if exit { "hidden" } else { "visible" })));
    if a.cls == "entr" { kids.push(show(i, "0")); }
    let io = if exit { "out" } else { "in" };
    let filter = |i: &mut Ids, f: &str| e("p:animEffect").with("transition", io).with("filter", f).child(bhvr(i.ctn().with("dur", &dur), &[]));
    let ramp = |i: &mut Ids, attr: &str, from: &str, to: &str| {
        let (f, t) = if exit { (to, from) } else { (from, to) };
        let tav = |tm: &str, v: &str| e("p:tav").with("tm", tm).child(e("p:val").child(if attr == "style.rotation" { e("p:fltVal").with("val", v) } else { e("p:strVal").with("val", v) }));
        e("p:anim").with("calcmode", "lin").with("valueType", "num").child(bhvr(i.ctn().with("dur", &dur).with("fill", "hold"), &[attr]).with("additive", "base")).child(e("p:tavLst").child(tav("0", f)).child(tav("100000", t)))
    };
    match a.fx.as_str() {
        "fade" => kids.push(filter(i, "fade")),
        "wipe" => kids.push(filter(i, &format!("wipe({})", match a.dir.as_deref() { Some("l") => "left", Some("r") => "right", Some("u") => "up", _ => "down" }))),
        "fly" => {
            let d = way.unwrap_or("d");
            let x = if d.contains('l') { "0-#ppt_w/2" } else if d.contains('r') { "1+#ppt_w/2" } else { "#ppt_x" };
            let y = if d.contains('u') { "0-#ppt_h/2" } else if d.contains('d') { "1+#ppt_h/2" } else { "#ppt_y" };
            kids.push(ramp(i, "ppt_x", x, "#ppt_x")); kids.push(ramp(i, "ppt_y", y, "#ppt_y"));
        }
        _ if a.cls == "path" => kids.push(e("p:animMotion").with("origin", "layout").with("path", a.path.as_deref().unwrap_or("M 0 0 L 0.25 0 E")).with("pathEditMode", "relative").child(bhvr(i.ctn().with("dur", &dur).with("fill", "hold"), &["ppt_x", "ppt_y"]))),
        "blinds" => kids.push(filter(i, if way == Some("v") { "blinds(vertical)" } else { "blinds(horizontal)" })),
        "circle" | "box" | "diamond" | "plus" => kids.push(filter(i, &format!("{}({})", a.fx, way.unwrap_or("out")))),
        "split" => kids.push(filter(i, match way { Some("in") => "barn(inVertical)", Some("hin") => "barn(inHorizontal)", Some("hout") => "barn(outHorizontal)", _ => "barn(outVertical)" })),
        "wheel" => kids.push(filter(i, &format!("wheel({})", way.unwrap_or("1")))),
        "peek" => {
            let (attr, far, open, shut) = match way { Some("l") => ("ppt_x", "#ppt_x-#ppt_w*1.125000", "right", "left"), Some("r") => ("ppt_x", "#ppt_x+#ppt_w*1.125000", "left", "right"), Some("u") => ("ppt_y", "#ppt_y-#ppt_h*1.125000", "down", "up"), _ => ("ppt_y", "#ppt_y+#ppt_h*1.125000", "up", "down") };
            kids.push(ramp(i, attr, far, &format!("#{attr}")));
            kids.push(filter(i, &format!("wipe({})", if exit { shut } else { open })));
        }
        "float" => { kids.push(filter(i, "fade")); kids.push(ramp(i, "ppt_x", "#ppt_x", "#ppt_x")); kids.push(ramp(i, "ppt_y", if way == Some("d") { "#ppt_y-.1" } else { "#ppt_y+.1" }, "#ppt_y")); }
        "turn" => { kids.push(ramp(i, "ppt_w", "0", "#ppt_w")); kids.push(ramp(i, "ppt_h", "0", "#ppt_h")); kids.push(ramp(i, "style.rotation", "90", "0")); kids.push(filter(i, "fade")); }
        "clear" => {
            let still = |i: &mut Ids, by: &str| { let mut b = bhvr(i.ctn().with("dur", "indefinite"), if by == "PPT" { &["style.opacity"] } else { &[] }); b.set("rctx", by); b };
            kids.push(e("p:set").child(still(i, "PPT")).child(e("p:to").child(e("p:strVal").with("val", "0.5"))));
            kids.push(e("p:animEffect").with("filter", "image").with("prLst", "opacity: 0.5").child(still(i, "IE")));
        }
        "teeter" => for (n, by) in ["120000", "-240000", "240000", "-240000", "120000"].iter().enumerate() {
            let step = a.dur.0.max(5) / 5;
            let mut t = i.ctn().with("dur", &(if n == 4 { a.dur.0.max(5) - step * 4 } else { step }).to_string()).with("fill", "hold");
            t.push(cond(&(step * n as i64).to_string()));
            kids.push(e("p:animRot").with("by", by).child(bhvr(t, &["r"])));
        },
        "blink" => {
            let tav = |tm: &str, v: &str| e("p:tav").with("tm", tm).child(e("p:val").child(e("p:strVal").with("val", v)));
            kids.push(e("p:anim").with("calcmode", "discrete").with("valueType", "str").child(bhvr(i.ctn().with("dur", &dur), &["style.visibility"])).child(e("p:tavLst").child(tav("0", "hidden")).child(tav("50000", "visible"))));
        }
        "zoom" => { kids.push(ramp(i, "ppt_w", "0", "#ppt_w")); kids.push(ramp(i, "ppt_h", "0", "#ppt_h")); }
        "grow" => { let n = (a.amt.map_or(150, |n| n.0) * 1000).to_string(); kids.push(e("p:animScale").child(bhvr(i.ctn().with("dur", &dur).with("fill", "hold"), &[])).child(e("p:by").with("x", &n).with("y", &n))); }
        "spin" => kids.push(e("p:animRot").with("by", &(a.amt.map_or(360, |n| n.0) * 60000).to_string()).child(bhvr(i.ctn().with("dur", &dur).with("fill", "hold"), &["r"]))),
        _ => {}
    }
    if exit { kids.push(show(i, &(a.dur.0 - 1).max(0).to_string())); }
    e("p:par").child(outer.child(kids))
}
pub fn write(root: &mut Xml, s: &Slide) {
    fn ids(l: &[El], out: &mut Vec<N>) { for x in l { out.push(x.id); ids(&x.kids, out); } }
    let mut alive = vec![];
    ids(&s.els, &mut alive);
    let anims: Vec<&Anim> = s.anims.iter().filter(|a| alive.contains(&a.el)).collect();
    if read(root).iter().collect::<Vec<_>>() == anims { return; }
    // Effects on one shape are told apart by a number each. Those that bring in its paragraphs one by one share theirs.
    let built: Vec<Xml> = root.at("p:timing/p:bldLst").map(|l| l.elements().cloned().collect()).unwrap_or_default();
    let mut last: std::collections::HashMap<N, (usize, bool, &str, &str)> = Default::default();
    let groups_of: Vec<Option<usize>> = anims.iter().map(|a| {
        // PowerPoint gives effects on the fill or the outline alone no number.
        if a.cls == "emph" && matches!(a.fx.as_str(), "fillcolor" | "linecolor") { return None; }
        if !s.els.iter().any(|x| x.id == a.el && x.kind == "sp") && !built.iter().any(|b| b.name != "p:bldP" && num(b, "spid") == Some(a.el)) { return None; }
        let n = match last.get(&a.el) { Some(l) if l.1 && a.para.is_some() && (l.2, l.3) == (a.cls.as_str(), a.fx.as_str()) => l.0, Some(l) => l.0 + 1, None => 0 };
        last.insert(a.el, (n, a.para.is_some(), &a.cls, &a.fx));
        Some(n)
    }).collect();
    let mut i = Ids(2);
    let mut seq = e("p:childTnLst");
    // Three levels: a click, the groups that follow each other within it, and the effects that start together.
    let mut k = 0;
    while k < anims.len() {
        let auto = k == 0 && anims[0].on != "click";
        let mut c = e("p:stCondLst").child(e("p:cond").with("delay", "indefinite"));
        if auto { c.push(e("p:cond").with("evt", "onBegin").with("delay", "0").child(e("p:tn").with("val", "2"))); }
        let outer = i.ctn().with("fill", "hold").child(c);
        let (mut groups, mut start, mut from) = (e("p:childTnLst"), 0, true);
        while k < anims.len() && (from || anims[k].on != "click") {
            from = false;
            let g = i.ctn().with("fill", "hold").child(cond(&start.to_string()));
            let (mut list, mut len, mut first) = (e("p:childTnLst"), 0, true);
            while k < anims.len() && (first || anims[k].on == "with") { first = false; list.push(effect(anims[k], groups_of[k], &mut i)); len = len.max(anims[k].delay.0 + anims[k].dur.0); k += 1; }
            groups.push(e("p:par").child(g.child(list)));
            start += len;
        }
        seq.push(e("p:par").child(outer.child(groups)));
    }
    let go = |tag: &str, evt: &str| e(tag).child(e("p:cond").with("evt", evt).with("delay", "0").child(e("p:tgtEl").child(e("p:sldTgt"))));
    let main = e("p:seq").with("concurrent", "1").with("nextAc", "seek").child(e("p:cTn").with("id", "2").with("dur", "indefinite").with("nodeType", "mainSeq").child(seq)).child(go("p:prevCondLst", "onPrev")).child(go("p:nextCondLst", "onNext"));
    // Sounds, films and effects started by clicking a shape sit beside the main sequence.
    let mut others: Vec<Xml> = root.get("p:timing").and_then(|t| t.at("p:tnLst/p:par/p:cTn/p:childTnLst")).map(|l| l.elements().filter(|c| find(c, &|x| x.attr("nodeType") == Some("mainSeq")).is_none()).cloned().collect()).unwrap_or_default();
    for o in &mut others { i.number(o); }
    if anims.is_empty() && others.is_empty() { root.remove("p:timing"); return; }
    let mut all = e("p:childTnLst");
    if !anims.is_empty() { all.push(main); }
    for o in others { all.push(o); }
    let mut t = e("p:timing").child(e("p:tnLst").child(e("p:par").child(e("p:cTn").with("id", "1").with("dur", "indefinite").with("restart", "never").with("nodeType", "tmRoot").child(all))));
    let mut b = e("p:bldLst");
    let mut seen = vec![];
    for (a, g) in anims.iter().zip(&groups_of) {
        let Some(g) = g else { continue };
        if seen.contains(&(a.el, *g)) { continue; }
        seen.push((a.el, *g));
        // Charts and diagrams are built in their own ways, which the app does not change.
        let was = built.iter().find(|b| num(b, "spid") == Some(a.el) && num(b, "grpId") == Some(N(*g as i64)) && (b.name != "p:bldP" || (b.attr("build").is_some() == a.para.is_some())));
        let p = was.cloned().unwrap_or_else(|| { let mut p = e("p:bldP").with("spid", &a.el.to_string()).with("grpId", &g.to_string());
            if a.para.is_some() { p.set("build", "p"); } else { p.set("animBg", "1"); } p });
        b.push(p);
    }
    if !b.children.is_empty() { t.push(b); }
    put(root, &["p:timing"], Some(t), &SLD);
}
