//! Comments: read in both of PowerPoint's forms, written in the current one.
use crate::{model::*, read::{from_str, num, to_str}, write::put, NS_A, NS_P14, NS_R};
use ooxml::{Package, Rel, Xml};
use std::hash::{BuildHasher, Hasher};

pub const KIND: &str = "http://schemas.microsoft.com/office/2018/10/relationships/comments";
pub const AUTHORS: &str = "http://schemas.microsoft.com/office/2018/10/relationships/authors";
const NS: &str = "http://schemas.microsoft.com/office/powerpoint/2018/8/main";
const CM: [&str; 9] = ["pc:sldMkLst", "ac:deMkLst", "ac:txMkLst", "ac:tcMkLst", "p188:unknownAnchor", "p188:pos", "p188:replyLst", "p188:txBody", "p188:extLst"];
/// A step of the old form's grid in EMU.
const GRID: f64 = 1587.5;
fn e(n: &str) -> Xml { Xml::new(n) }
fn guid() -> String {
    let r = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let (a, b) = (r(), r());
    format!("{{{:08X}-{:04X}-4{:03X}-A{:03X}-{:012X}}}", a >> 32, (a >> 16) & 0xffff, a & 0xfff, b >> 52, b & 0xffff_ffff_ffff)
}
fn find<'a>(x: &'a Xml, n: &str) -> Option<&'a Xml> { if x.name == n { return Some(x); } x.elements().find_map(|c| find(c, n)) }
fn initials(n: &str) -> String { n.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect::<String>().to_uppercase() }

/// Names and initials by the id that comments use for them.
type People = Vec<(String, String, String)>;
fn people(p: &Package, main: &str) -> People {
    p.rels(main).iter().filter(|r| r.kind.ends_with("/authors") || r.kind.ends_with("/commentAuthors")).filter_map(|r| p.xml(&r.target)?.ok()).flat_map(|x| x.elements().map(|a| (a.attr("id").unwrap_or("").to_string(), a.attr("name").unwrap_or("").to_string(), a.attr("initials").unwrap_or("").to_string())).collect::<Vec<_>>()).collect()
}
fn words(x: &Xml) -> String {
    fn all(x: &Xml, s: &mut String) { if x.name == "a:t" { s.push_str(&x.content()); } else if x.name == "a:br" { s.push('\n'); } for c in x.elements() { all(c, s); } }
    x.get("p188:txBody").map(|b| b.all("a:p").map(|p| { let mut s = String::new(); all(p, &mut s); s }).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}
fn modern(x: &Xml, who: &People) -> Comment {
    let a = who.iter().find(|a| Some(a.0.as_str()) == x.attr("authorId")).cloned().unwrap_or_default();
    Comment { id: x.attr("id").unwrap_or("").into(), author: a.1, ini: a.2, text: words(x), date: x.attr("created").unwrap_or("").into(), x: x.get("p188:pos").and_then(|p| num(p, "x")).unwrap_or_default(), y: x.get("p188:pos").and_then(|p| num(p, "y")).unwrap_or_default(),
        el: x.get("ac:deMkLst").or(x.get("ac:txMkLst")).and_then(|m| find(m, "ac:spMk")).and_then(|s| num(s, "id")), done: matches!(x.attr("status"), Some("resolved" | "closed")), replies: x.get("p188:replyLst").into_iter().flat_map(|l| l.elements()).map(|r| modern(r, who)).collect(), raw: Some(to_str(x)) }
}
/// The comments in the parts that a slide points at.
pub fn read(p: &Package, main: &str, parts: &[String]) -> Vec<Comment> {
    let who = people(p, main);
    let mut out: Vec<Comment> = vec![];
    for x in parts.iter().filter_map(|t| p.xml(t)?.ok()) {
        if x.name == "p188:cmLst" { out.extend(x.all("p188:cm").map(|c| modern(c, &who))); continue; }
        let mut late = vec![];
        for c in x.all("p:cm") {
            let a = c.attr("authorId").unwrap_or("");
            let key = |a: &str, i: &str| format!("{a}:{i}");
            let q = who.iter().find(|w| w.0 == a).cloned().unwrap_or_default();
            let at = |k: &str| N((c.get("p:pos").and_then(|p| num(p, k)).unwrap_or_default().0 as f64 * GRID).round() as i64);
            let n = Comment { id: key(a, c.attr("idx").unwrap_or("")), author: q.1, ini: q.2, text: c.get("p:text").map(|t| t.content()).unwrap_or_default(), date: c.attr("dt").unwrap_or("").into(), x: at("x"), y: at("y"), ..Comment::default() };
            match find(c, "p15:parentCm") { Some(m) => late.push((key(m.attr("authorId").unwrap_or(""), m.attr("idx").unwrap_or("")), n)), None => out.push(n) }
        }
        for (to, n) in late { if let Some(c) = out.iter_mut().find(|c| c.id == to || c.replies.iter().any(|r| r.id == to)) { c.replies.push(n); } else { out.push(n); } }
    }
    out
}

pub struct Writer { who: People, added: Vec<usize> }
impl Writer {
    pub fn new(p: &Package, main: &str) -> Writer { Writer { who: people(p, main).into_iter().filter(|w| w.0.starts_with('{')).collect(), added: vec![] } }
    fn person(&mut self, c: &Comment) -> String {
        let name = if c.author.is_empty() { "Author" } else { &c.author };
        if let Some(w) = self.who.iter().find(|w| w.1 == name) { return w.0.clone(); }
        self.added.push(self.who.len());
        self.who.push((guid(), name.into(), if c.ini.is_empty() { initials(name) } else { c.ini.clone() }));
        self.who[self.who.len() - 1].0.clone()
    }
    fn one(&mut self, tag: &str, c: &Comment, slide: Option<(&str, i64)>) -> Xml {
        let old = c.raw.as_deref().and_then(from_str);
        let fresh = old.is_none();
        let mut x = old.unwrap_or_else(|| { let id = if c.id.starts_with('{') { c.id.clone() } else { guid() }; e(tag).with("id", &id).with("authorId", "").with("created", if c.date.is_empty() { "2026-01-01T00:00:00.000" } else { &c.date }) });
        if fresh {
            let a = self.person(c); x.set("authorId", &a);
            if let Some((cid, sid)) = slide {
                x.push(e("pc:sldMkLst").with("xmlns:pc", "http://schemas.microsoft.com/office/powerpoint/2013/main/command").child(e("pc:docMk")).child(e("pc:sldMk").with("cId", cid).with("sldId", &sid.to_string())));
            }
        }
        if slide.is_some() {
            let was = modern(&x, &self.who);
            if was.done != c.done { if c.done { x.set("status", "resolved") } else { x.unset("status") } }
            if (was.x, was.y) != (c.x, c.y) || fresh { put(&mut x, &["p188:pos"], Some(e("p188:pos").with("x", &c.x.to_string()).with("y", &c.y.to_string())), &CM); }
            let r: Vec<Xml> = c.replies.iter().map(|r| self.one("p188:reply", r, None)).collect();
            let list = (!r.is_empty()).then(|| { let mut l = e("p188:replyLst"); for q in r { l.push(q); } l });
            put(&mut x, &["p188:replyLst"], list, &CM);
        }
        if fresh || words(&x) != c.text {
            let mut b = e("p188:txBody").child(e("a:bodyPr")).child(e("a:lstStyle"));
            for l in c.text.split('\n') { let mut p = e("a:p"); if !l.is_empty() { p.push(e("a:r").child(e("a:rPr").with("lang", "en-GB")).child(e("a:t").text(l))); } b.push(p); }
            put(&mut x, &["p188:txBody"], Some(b), &CM);
        }
        x
    }
    /// A new part with the comments of one slide. `cid` is the slide's own number, `sid` its number in the deck.
    pub fn part(&mut self, list: &[Comment], cid: &str, sid: i64) -> Xml {
        let mut x = e("p188:cmLst").with("xmlns:a", NS_A).with("xmlns:r", NS_R).with("xmlns:p188", NS);
        for c in list { x.push(self.one("p188:cm", c, Some((cid, sid)))); }
        x
    }
    /// Writes who the authors are, if there are new ones. Returns the part to give a content type.
    pub fn finish(&self, out: &mut Package, rels: &mut Vec<Rel>, id: String) -> Option<String> {
        if self.added.is_empty() { return None; }
        let had = rels.iter().find(|r| r.kind == AUTHORS).map(|r| r.target.clone());
        let part = had.clone().unwrap_or_else(|| "ppt/authors.xml".into());
        let mut x = had.and_then(|p| out.xml(&p)).and_then(Result::ok).unwrap_or_else(|| e("p188:authorLst").with("xmlns:a", NS_A).with("xmlns:r", NS_R).with("xmlns:p188", NS));
        for i in &self.added { let w = &self.who[*i]; x.push(e("p188:author").with("id", &w.0).with("name", &w.1).with("initials", &w.2).with("userId", &w.1).with("providerId", "None")); }
        if !rels.iter().any(|r| r.kind == AUTHORS) { rels.push(Rel { id, kind: AUTHORS.into(), target: part.clone(), external: false }); }
        out.set_xml(&part, &x);
        Some(part)
    }
}
/// The number that PowerPoint knows a slide by. A slide without one gets it.
pub fn creation(slide: &mut Xml) -> String {
    if let Some(v) = slide.get("p:cSld").and_then(|c| c.get("p:extLst")).and_then(|l| find(l, "p14:creationId")).and_then(|c| c.attr("val")) { return v.into(); }
    let v = (std::collections::hash_map::RandomState::new().build_hasher().finish() as u32).max(1).to_string();
    if let Some(c) = slide.get_mut("p:cSld") {
        let mut l = c.get("p:extLst").cloned().unwrap_or_else(|| e("p:extLst"));
        l.push(e("p:ext").with("uri", "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}").child(e("p14:creationId").with("xmlns:p14", NS_P14).with("val", &v)));
        put(c, &["p:extLst"], Some(l), &["p:bg", "p:spTree", "p:custDataLst", "p:controls", "p:extLst"]);
    }
    v
}
