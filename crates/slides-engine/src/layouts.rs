//! The layout, colour and style definitions that a diagram carries, so that PowerPoint can lay it out again.
//! The window draws the same arrangements in smart.js.
const Q: &str = "urn:microsoft.com/office/officeart/2005/8/";
const NS: &str = r#"xmlns="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

fn alg(t: &str, params: &[(&str, &str)]) -> String { format!(r#"<alg type="{t}">{}</alg>"#, params.iter().map(|(k, v)| format!(r#"<param type="{k}" val="{v}"/>"#)).collect::<String>()) }
/// The same arrangement from the left or, when the diagram is reversed, from the right.
fn way(t: &str, norm: &[(&str, &str)], rev: &[(&str, &str)]) -> String { format!(r#"<choose name="way"><if name="n" func="var" arg="dir" op="equ" val="norm">{}</if><else name="r">{}</else></choose>"#, alg(t, norm), alg(t, rev)) }
fn shape(t: &str, adj: &[f64]) -> String {
    let a: String = adj.iter().enumerate().map(|(i, v)| format!(r#"<adj idx="{}" val="{v}"/>"#, i + 1)).collect();
    format!(r#"<shape{} r:blip=""><adjLst>{a}</adjLst></shape>"#, if t.is_empty() { String::new() } else { format!(r#" type="{t}""#) })
}
/// `s` is a list such as "w ch:node = w ch:other * 0.6": what is set, for whom, from what, times how much.
fn constrs(s: &str) -> String {
    let mut o = String::from("<constrLst>");
    for l in s.split(';').map(str::trim).filter(|l| !l.is_empty()) {
        let (a, b) = l.split_once(['=', '~']).unwrap_or((l, ""));
        let who = |w: Option<&str>, r: bool| w.and_then(|w| w.split_once(':')).map_or(String::new(), |(f, n)| {
            let (f1, f2) = if r { ("refFor", if n.starts_with('@') { "refPtType" } else { "refForName" }) } else { ("for", if n.starts_with('@') { "ptType" } else { "forName" }) };
            format!(r#" {f1}="{f}" {f2}="{}""#, n.trim_start_matches('@'))
        });
        let mut p = a.split_whitespace();
        o += &format!(r#"<constr type="{}"{}"#, p.next().unwrap_or(""), who(p.next(), false));
        if l.contains('~') { o += r#" op="equ""#; }
        let (b, f) = b.split_once('*').map_or((b.trim(), ""), |(b, f)| (b.trim(), f.trim()));
        if let Ok(v) = b.parse::<f64>() { o += &format!(r#" val="{v}""#); }
        else if !b.is_empty() { let mut p = b.split_whitespace(); o += &format!(r#" refType="{}"{}"#, p.next().unwrap_or(""), who(p.next(), true)); if !f.is_empty() { o += &format!(r#" fact="{f}""#); } }
        o += "/>";
    }
    o + "</constrLst>"
}
const SHRINK: &str = r#"<ruleLst><rule type="primFontSz" val="5" fact="NaN" max="NaN"/></ruleLst>"#;
const MARG: &str = "tMarg = primFontSz * 0.3; bMarg = primFontSz * 0.3; lMarg = primFontSz * 0.3; rMarg = primFontSz * 0.3;";
const VARS: &str = r#"<varLst><dir/><resizeHandles val="exact"/></varLst>"#;
/// A box holding an item and, as bullets, everything below it.
fn text(name: &str, label: &str, shp: String, of: &str, more: &str) -> String {
    format!(r#"<layoutNode name="{name}" styleLbl="{label}"><varLst><bulletEnabled val="1"/></varLst><alg type="tx"/>{shp}{of}{}{SHRINK}</layoutNode>"#, constrs(&format!("{MARG}{more}")))
}
const SELF: &str = r#"<presOf axis="desOrSelf" ptType="node"/>"#;
const OWN: &str = r#"<presOf axis="self" ptType="node"/>"#;
const BELOW: &str = r#"<presOf axis="des" ptType="node"/>"#;
const GAP: &str = r#"<forEach name="gaps" axis="followSib" ptType="sibTrans" cnt="1"><layoutNode name="sibTrans"><alg type="sp"/><shape r:blip=""><adjLst/></shape><presOf/><constrLst/><ruleLst/></layoutNode></forEach>"#;
fn arrows() -> String {
    format!(r#"<forEach name="arrows" axis="followSib" ptType="sibTrans" cnt="1"><layoutNode name="sibTrans" styleLbl="sibTrans2D1">{}{}<presOf axis="self"/>{}<ruleLst/><layoutNode name="connectorText">{}<shape type="conn" r:blip="" hideGeom="1"><adjLst/></shape><presOf axis="self"/>{}{SHRINK}</layoutNode></layoutNode></forEach>"#,
        alg("conn", &[("begPts", "auto"), ("endPts", "auto")]), shape("conn", &[]), constrs("h = w * 0.62; connDist; begPad = connDist * 0.25; endPad = connDist * 0.22"), alg("tx", &[("autoTxRot", "grav")]), constrs("lMarg; rMarg; tMarg; bMarg"))
}
fn each(body: String) -> String { format!(r#"<forEach name="items" axis="ch" ptType="node">{body}</forEach>"#) }
fn root(name: &str, a: String, c: &str, body: String) -> String { format!(r#"<layoutNode name="{name}">{VARS}{a}{}<presOf/>{}<ruleLst/>{body}</layoutNode>"#, shape("", &[]), constrs(c)) }

const PYRAMID: usize = 8;
/// Where the circles of a Venn diagram stand, in parts of the square around them: middle x, middle y, diameter.
pub fn venn(n: usize) -> Vec<(f64, f64, f64)> {
    let d = match n { 0 | 1 => 1.0, 2 => 0.58, 3 => 0.6, 4 => 0.52, 5 => 0.46, _ => 0.4 };
    let r = if n < 2 { 0.0 } else { (1.0 - d) / 2.0 };
    (0..n).map(|i| { let a = std::f64::consts::TAU * i as f64 / n as f64 - if n == 2 { std::f64::consts::PI } else { std::f64::consts::FRAC_PI_2 }; ((0.5 + r * a.cos()), (0.5 + r * a.sin()), d) }).collect()
}
/// A step is only as tall as its arrow until something stands below it.
fn step(s: &str) -> String { format!(r#"<choose name="tall"><if name="deep" axis="ch" ptType="node" func="cnt" op="gte" val="1">{}</if><else name="flat">{}</else></choose>"#, constrs(&format!("h = w * 0.9; {s}")), constrs(&format!("h = w * 0.4; {s}"))) }
/// An organisation chart or a tree: a box, the lines to those below it, and the same again for each of them.
fn tree(across: bool, org: bool) -> String {
    // Conditions need names of their own, or PowerPoint refuses the whole definition.
    let at = std::cell::Cell::new(0);
    let kids = || if across { alg("hierChild", &[("linDir", "fromT"), ("chAlign", "l")]) } else { at.set(at.get() + 1); way("hierChild", &[("linDir", "fromL")], &[("linDir", "fromR")]).replace("name=\"n\"", &format!("name=\"n{}\"", at.get())).replace("name=\"r\"", &format!("name=\"r{}\"", at.get())).replace("name=\"way\"", &format!("name=\"way{}\"", at.get())) };
    let hang = if across { alg("hierRoot", &[("hierAlign", "lCtrCh")]) } else { alg("hierRoot", &[("hierAlign", "tCtrCh")]) };
    let line = |name: &str, side: &str| format!(r#"<layoutNode name="{name}" styleLbl="parChTrans1D2">{}<shape type="conn" r:blip="" zOrderOff="-99999"><adjLst/></shape><presOf axis="self"/>{}<ruleLst/></layoutNode>"#, alg("conn", &[("connRout", "bend"), ("dim", "1D"), ("endSty", "noArr"), ("begPts", if across { "midR" } else { "bCtr" }), ("endPts", if across { "midL" } else { side })]), constrs("begPad; endPad"));
    let shp = || if across { shape("roundRect", &[0.1]) } else { shape("rect", &[]) };
    let node = |n: u32, below: String| { let l = if n == 1 { "node0" } else { "node2" }; format!(r#"<layoutNode name="root{n}"><varLst><hierBranch val="init"/></varLst>{hang}{}<presOf/><constrLst/><ruleLst/>{}{below}</layoutNode>"#, shape("", &[]), text(&format!("text{n}"), l, shp(), OWN, "")) };
    let asst = if org { format!(r#"<layoutNode name="assistants">{}{}<presOf/><constrLst/><ruleLst/><forEach name="toAsst" axis="ch" ptType="asst"><forEach name="asstLine" axis="precedSib" ptType="parTrans" st="-1" cnt="1">{}</forEach><layoutNode name="root3"><varLst><hierBranch val="init"/></varLst>{hang}{}<presOf/><constrLst/><ruleLst/>{}</layoutNode></forEach></layoutNode>"#, alg("hierChild", &[("chAlign", "l"), ("linDir", "fromL"), ("secChAlign", "t"), ("secLinDir", "fromT")]), shape("", &[]), line("line3", "midL midR"), shape("", &[]), text("text3", "asst1", shp(), r#"<presOf axis="self" ptType="asst"/>"#, "")) } else { String::new() };
    let below = |first: bool| format!(r#"<layoutNode name="children{}">{}{}<presOf/><constrLst/><ruleLst/>{}</layoutNode>"#, if first { 1 } else { 2 }, kids(), shape("", &[]), if first { format!(r#"<forEach name="deeper" axis="ch" ptType="nonAsst"><forEach name="lines" axis="precedSib" ptType="parTrans" st="-1" cnt="1">{}</forEach>{}</forEach>"#, line("line", "tCtr"), node(2, r#"<layoutNode name="children2">KIDS<shape r:blip=""><adjLst/></shape><presOf/><constrLst/><ruleLst/><forEach name="again" ref="deeper"/></layoutNode>"#.replace("KIDS", &kids()))) } else { String::new() });
    let c = if across { "w des:text1 = w; w des:text2 = w des:text1; h des:text1 = w des:text1 * 0.5; h des:text2 = w des:text1 * 0.5; sibSp = w des:text1 * 0.075; sibSp des:children1 = w des:text1 * 0.075; sibSp des:children2 = w des:text1 * 0.075; sp des:root1 = w des:text1 * 0.4; sp des:root2 = w des:text1 * 0.4; primFontSz des:text1 ~ 65; primFontSz des:text2 ~ primFontSz des:text1" }
        else { "w des:text1 = w; w des:text2 = w des:text1; w des:text3 = w des:text1; h des:text1 = w des:text1 * 0.5; h des:text2 = w des:text1 * 0.5; h des:text3 = w des:text1 * 0.5; sibSp = w des:text1 * 0.21; sibSp des:children1 = w des:text1 * 0.21; sibSp des:children2 = w des:text1 * 0.21; sp des:root1 = w des:text1 * 0.21; sp des:root2 = w des:text1 * 0.21; primFontSz des:text1 ~ 65; primFontSz des:text2 ~ primFontSz des:text1; primFontSz des:text3 ~ primFontSz des:text1" };
    root("tree", kids(), c, each(node(1, below(true) + &asst)))
}

/// PowerPoint's names, shown when it meets a definition it did not make.
fn title(id: &str) -> &'static str { match id { "default" => "Basic Block List", "vList2" => "Vertical Bullet List", "process1" => "Basic Process", "chevron1" => "Basic Chevron Process", "cycle2" => "Basic Cycle", "orgChart1" => "Organization Chart", "hierarchy2" => "Horizontal Hierarchy", "pyramid1" => "Basic Pyramid", "venn1" => "Basic Venn", _ => "Basic Matrix" } }
pub const LAYOUTS: [(&str, &str); 10] = [("default", "list"), ("vList2", "list"), ("process1", "process"), ("chevron1", "process"), ("cycle2", "cycle"), ("orgChart1", "hierarchy"), ("hierarchy2", "hierarchy"), ("pyramid1", "pyramid"), ("venn1", "relationship"), ("matrix3", "matrix")];
pub fn layout(id: &str) -> Option<String> {
    let cat = LAYOUTS.iter().find(|l| l.0 == id)?.1;
    let body = match id {
        "default" => root("diagram", way("snake", &[("grDir", "tL"), ("flowDir", "row"), ("contDir", "sameDir"), ("off", "ctr")], &[("grDir", "tR"), ("flowDir", "row"), ("contDir", "sameDir"), ("off", "ctr")]),
            "w ch:node = w; h ch:node = w ch:node * 0.6; w ch:sibTrans = w ch:node * 0.1; sp = w ch:sibTrans; primFontSz ch:node ~ 65", each(text("node", "node1", shape("rect", &[]), SELF, "") + GAP)),
        "vList2" => root("linear", alg("lin", &[("linDir", "fromT"), ("vertAlign", "mid")]), "w ch:parentText = w; h ch:parentText = primFontSz ch:parentText * 0.52; w ch:childText = w; h ch:childText = primFontSz ch:parentText * 0.46; secFontSz ch:childText = primFontSz ch:parentText * 0.78; h ch:parentText ~; primFontSz ch:parentText ~ 65; h ch:spacer = primFontSz ch:parentText * 0.08",
            each(format!(r#"{}<choose name="kids"><if name="some" axis="ch" ptType="node" func="cnt" op="gte" val="1">{}</if><else name="none"><choose name="more"><if name="next" axis="par ch" ptType="doc node" func="cnt" op="gte" val="2"><forEach name="gaps" axis="followSib" ptType="sibTrans" cnt="1"><layoutNode name="spacer"><alg type="sp"/><shape r:blip=""><adjLst/></shape><presOf/><constrLst/><ruleLst/></layoutNode></forEach></if><else name="last"/></choose></else></choose>"#,
                r#"<layoutNode name="parentText" styleLbl="node1"><varLst><chMax val="0"/><bulletEnabled val="1"/></varLst><alg type="tx"><param type="parTxLTRAlign" val="l"/></alg><shape type="roundRect" r:blip=""><adjLst/></shape><presOf axis="self"/><constrLst><constr type="tMarg" refType="primFontSz" fact="0.3"/><constr type="bMarg" refType="primFontSz" fact="0.3"/><constr type="lMarg" refType="primFontSz" fact="0.3"/><constr type="rMarg" refType="primFontSz" fact="0.3"/></constrLst><ruleLst><rule type="h" val="INF" fact="NaN" max="NaN"/></ruleLst></layoutNode>"#,
                r#"<layoutNode name="childText" styleLbl="revTx"><varLst><bulletEnabled val="1"/></varLst><alg type="tx"><param type="stBulletLvl" val="1"/><param type="lnSpAfChP" val="20"/></alg><shape type="rect" r:blip=""><adjLst/></shape><presOf axis="des" ptType="node"/><constrLst><constr type="lMarg" refType="w" fact="0.09"/><constr type="rMarg" refType="primFontSz" fact="0.4"/><constr type="tMarg" refType="primFontSz" fact="0.1"/><constr type="bMarg" refType="primFontSz" fact="0.1"/></constrLst><ruleLst><rule type="h" val="INF" fact="NaN" max="NaN"/></ruleLst></layoutNode>"#))).replacen("</constrLst><ruleLst/>", r#"</constrLst><ruleLst><rule type="primFontSz" for="ch" forName="parentText" val="5" fact="NaN" max="NaN"/></ruleLst>"#, 1),
        "process1" => root("process", way("lin", &[("linDir", "fromL")], &[("linDir", "fromR")]), "w ch:@node = w; h ch:@node ~; primFontSz ch:@node ~ 65; w ch:@sibTrans = w ch:@node * 0.4; h ch:@sibTrans ~",
            each(text("node", "node1", shape("roundRect", &[0.1]), SELF, "h = w * 0.6") + &arrows())),
        "chevron1" => root("chevrons", way("lin", &[("linDir", "fromL"), ("nodeVertAlign", "t")], &[("linDir", "fromR"), ("nodeVertAlign", "t")]), "w ch:step = w; primFontSz des:chevron ~ 65; w ch:space = w ch:step * -0.1",
            each(format!(r#"<layoutNode name="step"><alg type="composite"/>{}<presOf/>{}<ruleLst/>{}<choose name="kids"><if name="some" axis="ch" ptType="node" func="cnt" op="gte" val="1">{}</if><else name="none"/></choose></layoutNode><forEach name="gaps" axis="followSib" ptType="sibTrans" cnt="1"><layoutNode name="space"><alg type="sp"/><shape r:blip=""><adjLst/></shape><presOf/><constrLst/><ruleLst/></layoutNode></forEach>"#, shape("", &[]),
                step("w ch:chevron = w; h ch:chevron = w ch:chevron * 0.4; t ch:chevron; l ch:chevron; w ch:below = w ch:chevron * 0.8; h ch:below = w ch:chevron * 0.45; t ch:below = h ch:chevron * 1.125; l ch:below; secFontSz ch:below ~ 65"),
                text("chevron", "node1", format!(r#"<choose name="side"><if name="n2" func="var" arg="dir" op="equ" val="norm">{}</if><else name="r2"><shape type="chevron" r:blip="" rot="180"><adjLst/></shape></else></choose>"#, shape("chevron", &[])), OWN, ""),
                format_args!(r#"<layoutNode name="below" styleLbl="revTx"><varLst><bulletEnabled val="1"/></varLst>{}{}{BELOW}<constrLst><constr type="secFontSz" val="65"/><constr type="primFontSz" refType="secFontSz"/></constrLst><ruleLst><rule type="secFontSz" val="5" fact="NaN" max="NaN"/></ruleLst></layoutNode>"#, alg("tx", &[("stBulletLvl", "1")]), shape("rect", &[]))))),
        "cycle2" => root("cycle", way("cycle", &[("stAng", "0"), ("spanAng", "360")], &[("stAng", "0"), ("spanAng", "-360")]), "w ch:@node = w; w ch:@sibTrans = w ch:@node * 0.35; sibSp = w ch:@node * 0.35; primFontSz ch:@node ~ 65",
            each(text("node", "node1", shape("ellipse", &[]), SELF, "h = w") + &format!(r#"<choose name="many"><if name="two" axis="par ch" ptType="doc node" func="cnt" op="gte" val="2">{}</if><else name="one"/></choose>"#, arrows().replace("cnt=\"1\"", "hideLastTrans=\"0\" cnt=\"1\"")))),
        "orgChart1" => tree(false, true),
        "hierarchy2" => tree(true, false),
        "pyramid1" => {
            let mut pick = String::from(r#"<choose name="count">"#);
            for n in 1..=PYRAMID {
                let c: String = (1..=n).map(|i| { let (w, h) = (i as f64 / n as f64, 1.0 / n as f64); format!("ctrX ch:side{i} = w * 0.5; t ch:side{i} = h * {0:.5}; w ch:side{i} = w * {w:.5}; h ch:side{i} = h * {h:.5}; ctrX ch:level{i} = w * 0.5; t ch:level{i} = h * {0:.5}; w ch:level{i} = w * {1:.5}; h ch:level{i} = h * {h:.5}; primFontSz ch:level{i} ~ {2};", (i - 1) as f64 * h, w * 0.65, if i == 1 { "65" } else { "primFontSz ch:level1" }) }).collect();
                pick += &format!(r#"<if name="n{n}" axis="ch" ptType="node" func="cnt" op="{}" val="{n}">{}</if>"#, if n == PYRAMID { "gte" } else { "equ" }, constrs(&c));
            }
            pick += r#"<else name="none"><constrLst/></else></choose>"#;
            let nodes: String = (1..=PYRAMID).map(|i| format!(r#"<forEach name="f{i}" axis="ch" ptType="node" st="{i}" cnt="1"><layoutNode name="side{i}" styleLbl="node1"><alg type="sp"/>{}<presOf/><constrLst/><ruleLst/></layoutNode>{}</forEach>"#, shape("trapezoid", &[0.625]), text(&format!("level{i}"), "lnNode1", r#"<shape type="rect" r:blip="" hideGeom="1"><adjLst/></shape>"#.into(), SELF, ""))).collect();
            format!(r#"<layoutNode name="pyramid"><varLst><chMax val="{PYRAMID}"/><dir/><resizeHandles val="exact"/></varLst>{}{}<presOf/>{pick}<ruleLst/>{nodes}</layoutNode>"#, alg("composite", &[("ar", "1.25")]), shape("", &[]))
        }
        "venn1" => {
            let mut pick = String::from(r#"<choose name="count">"#);
            for n in 1..=7 {
                let c: String = venn(n).iter().enumerate().map(|(i, (x, y, d))| format!("ctrX ch:circle{0} = w * {x:.4}; ctrY ch:circle{0} = h * {y:.4}; w ch:circle{0} = w * {d}; h ch:circle{0} = h * {d}; primFontSz ch:circle{0} ~ {1};", i + 1, if i == 0 { "65" } else { "primFontSz ch:circle1" })).collect();
                pick += &format!(r#"<if name="n{n}" axis="ch" ptType="node" func="cnt" op="{}" val="{n}">{}</if>"#, if n == 7 { "gte" } else { "equ" }, constrs(&c));
            }
            pick += r#"<else name="none"><constrLst/></else></choose>"#;
            let nodes: String = (1..=7).map(|i| format!(r#"<forEach name="f{i}" axis="ch" ptType="node" st="{i}" cnt="1">{}</forEach>"#, text(&format!("circle{i}"), "vennNode1", shape("ellipse", &[]), SELF, ""))).collect();
            format!(r#"<layoutNode name="venn"><varLst><chMax val="7"/><dir/><resizeHandles val="exact"/></varLst>{}{}<presOf/>{pick}<ruleLst/>{nodes}</layoutNode>"#, alg("composite", &[("ar", "1")]), shape("", &[]))
        }
        "matrix3" => {
            let at = [(0.095, 0.095), (0.515, 0.095), (0.095, 0.515), (0.515, 0.515)];
            let side = |rev: bool| { let c: String = at.iter().enumerate().map(|(i, (x, y))| format!("l ch:quad{0} = w * {1}; t ch:quad{0} = h * {y}; w ch:quad{0} = w * 0.39; h ch:quad{0} = h * 0.39; primFontSz ch:quad{0} ~ {2};", i + 1, if rev { 0.61 - x } else { *x }, if i == 0 { "65" } else { "primFontSz ch:quad1" })).collect(); constrs(&format!("w ch:diamond = w; h ch:diamond = h; {c}")) };
            let nodes: String = (1..=4).map(|i| format!(r#"<forEach name="f{i}" axis="ch" ptType="node" st="{i}" cnt="1">{}</forEach>"#, text(&format!("quad{i}"), "node1", shape("roundRect", &[]), SELF, ""))).collect();
            format!(r#"<layoutNode name="matrix"><varLst><chMax val="4"/><dir/><resizeHandles val="exact"/></varLst>{}{}<presOf/><choose name="way"><if name="n" func="var" arg="dir" op="equ" val="norm">{}</if><else name="r">{}</else></choose><ruleLst/><layoutNode name="diamond" styleLbl="bgShp"><alg type="sp"/>{}<presOf/><constrLst/><ruleLst/></layoutNode>{nodes}</layoutNode>"#, alg("composite", &[("ar", "1")]), shape("", &[]), side(false), side(true), shape("diamond", &[]))
        }
        _ => return None,
    };
    let sample = |n: &str| format!("<{n}><dataModel><ptLst/><cxnLst/><bg/><whole/></dataModel></{n}>");
    Some(format!(r#"{HEAD}<layoutDef {NS} uniqueId="{Q}layout/{id}"><title val="{}"/><desc val=""/><catLst><cat type="{cat}" pri="1000"/></catLst>{}{}{}{body}</layoutDef>"#, title(id), sample("sampData"), sample("styleData"), sample("clrData")))
}

const NODES: &str = "node0 alignNode1 node1 lnNode1 node2 node3 node4 asst0 asst1 asst2 asst3 asst4";
const FAINT: &str = "sibTrans2D1 fgSibTrans2D1 bgSibTrans2D1 parChTrans2D1 parChTrans2D2 parChTrans2D3 parChTrans2D4";
const LINES: &str = "sibTrans1D1 parChTrans1D1 parChTrans1D2 parChTrans1D3 parChTrans1D4 callout";
const PLAIN: &str = "fgAcc1 conFgAcc1 alignAcc1 trAlignAcc1 bgAcc1 solidFgAcc1 solidAlignAcc1 solidBgAcc1 fgAcc0 fgAcc2 fgAcc3 fgAcc4";
const PALE: &str = "fgAccFollowNode1 alignAccFollowNode1 bgAccFollowNode1 bgShp fgShp trBgShp";
const PICS: &str = "fgImgPlace1 alignImgPlace1 bgImgPlace1";

/// `id` is "colorful1" or "accent" with a number and a way: _1 outlines, _2 fills, _3 a range from dark to light.
pub fn colors(id: &str) -> String {
    let (acc, kind) = id.strip_prefix("accent").and_then(|s| s.split_once('_')).unwrap_or(("2", "0"));
    let all = kind == "0";
    let base = if acc == "0" { "dk2".to_string() } else { format!("accent{acc}") };
    let c = |n: &str, m: &[(&str, i64)]| format!(r#"<a:schemeClr val="{n}">{}</a:schemeClr>"#, m.iter().map(|(k, v)| format!(r#"<a:{k} val="{v}"/>"#)).collect::<String>());
    let list = |tag: &str, meth: &str, v: String| if v.is_empty() { format!("<{tag}/>") } else { format!(r#"<{tag} meth="{meth}">{v}</{tag}>"#) };
    let main = |m: &[(&str, i64)]| if all { (2..=6).map(|i| c(&format!("accent{i}"), m)).collect::<String>() } else { c(&base, m) };
    let label = |name: &str, meth: &str, fill: String, lin: String, tx: &str| format!(r#"<styleLbl name="{name}">{}{}<effectClrLst/><txLinClrLst/>{}<txEffectClrLst/></styleLbl>"#, list("fillClrLst", meth, fill), list("linClrLst", if meth == "span" { "repeat" } else { meth }, lin), list("txFillClrLst", "repeat", if tx.is_empty() { String::new() } else { c(tx, &[]) }));
    let mut o = String::new();
    for n in NODES.split(' ') { o += &match kind {
        "1" => label(n, "repeat", c("lt1", &[]), c(&base, &[("shade", 80000)]), "dk1"),
        "3" => label(n, "span", c(&base, &[("lumMod", 75000)]) + &c(&base, &[("lumMod", 60000), ("lumOff", 40000)]), c("lt1", &[]), ""),
        _ => label(n, "repeat", main(&[]), c("lt1", &[]), ""),
    }; }
    o += &if kind == "1" { label("vennNode1", "repeat", c("lt1", &[("alpha", 50000)]), c(&base, &[("shade", 80000)]), "") } else { label("vennNode1", "repeat", main(&[("alpha", 50000)]), c("lt1", &[]), "") };
    for n in FAINT.split(' ') { o += &label(n, "repeat", main(&[("tint", 60000)]), main(&[("tint", 60000)]), ""); }
    for n in LINES.split(' ') { o += &label(n, "repeat", main(&[]), main(&[("shade", 60000)]), "tx1"); }
    for n in PLAIN.split(' ') { o += &label(n, "repeat", c("lt1", &[("alpha", 90000)]), main(&[]), "dk1"); }
    for n in PALE.split(' ') { o += &label(n, "repeat", c(if all { "accent2" } else { &base }, &[("tint", 40000)]), c(if all { "accent2" } else { &base }, &[]), "dk1"); }
    o += &label("dkBgShp", "repeat", main(&[("shade", 80000)]), main(&[]), "lt1");
    for n in PICS.split(' ') { o += &label(n, "repeat", main(&[("tint", 50000)]), c("lt1", &[]), "lt1"); }
    o += &label("revTx", "repeat", c("lt1", &[("alpha", 0)]), c("dk1", &[("alpha", 0)]), "tx1");
    let name = if all { "Colorful - Accent Colors".to_string() } else { format!("{} - {}", match kind { "1" => "Colored Outline", "3" => "Gradient Range", _ => "Colored Fill" }, if acc == "0" { "Dark 2".into() } else { format!("Accent {acc}") }) };
    let cat = if all { "colorful".into() } else if acc == "0" { "mainScheme".into() } else { format!("accent{acc}") };
    format!(r#"{HEAD}<colorsDef {NS} uniqueId="{Q}colors/{id}"><title val="{name}"/><desc val=""/><catLst><cat type="{cat}" pri="11000"/></catLst>{o}</colorsDef>"#)
}
/// Which of the theme's lines, fills and effects a style gives the boxes of a diagram.
pub fn refs(id: &str) -> (i64, i64, i64) { match id { "simple2" => (3, 1, 1), "simple3" => (0, 2, 1), "simple4" => (0, 3, 2), "simple5" => (0, 3, 3), _ => (2, 1, 0) } }
pub fn style(id: &str) -> String {
    let (l, f, e) = refs(id);
    let scene = r#"<scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></scene3d>"#;
    let label = |n: &str, l: i64, f: i64, e: i64, tx: &str| { let z = r#"<a:scrgbClr r="0" g="0" b="0"/>"#; format!(r#"<styleLbl name="{n}">{scene}<sp3d/><txPr/><style><a:lnRef idx="{l}">{z}</a:lnRef><a:fillRef idx="{f}">{z}</a:fillRef><a:effectRef idx="{e}">{z}</a:effectRef><a:fontRef idx="minor">{}</a:fontRef></style></styleLbl>"#, if tx.is_empty() { String::new() } else { format!(r#"<a:schemeClr val="{tx}"/>"#) }) };
    let mut o = String::new();
    for n in NODES.split(' ') { o += &label(n, l, f, e, "lt1"); }
    o += &label("vennNode1", l, f, e, "tx1");
    for n in FAINT.split(' ') { o += &label(n, 0, f, e, "lt1"); }
    for n in LINES.split(' ') { o += &label(n, if n == "sibTrans1D1" { 1 } else { 2 }, 0, 0, "tx1"); }
    for n in PLAIN.split(' ') { o += &label(n, 2, 1, 0, ""); }
    for n in PALE.split(' ').chain(["dkBgShp"]) { o += &label(n, 0, 1, 0, ""); }
    for n in PICS.split(' ') { o += &label(n, l, 1, e, ""); }
    o += &label("revTx", 0, 0, 0, "");
    format!(r#"{HEAD}<styleDef {NS} uniqueId="{Q}quickstyle/{id}"><title val="{}"/><desc val=""/><catLst><cat type="simple" pri="10100"/></catLst>{scene}{o}</styleDef>"#, match id { "simple2" => "White Outline", "simple3" => "Subtle Effect", "simple4" => "Moderate Effect", "simple5" => "Intense Effect", _ => "Simple Fill" })
}
