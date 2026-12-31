//! The container shared by .docx and .pptx files: a zip of XML parts that refer to each other.
//! Everything is kept, so parts an app does not understand survive being opened and saved.
use quick_xml::{events::{attributes::Attributes, BytesDecl, BytesEnd, BytesStart, BytesText, Event}, Reader, Writer};
use std::{collections::BTreeMap, io::{Cursor, Read, Write}, path::Path};

const MAX_TOTAL: u64 = 1 << 30; // a small damaged file must not unpack into all of memory
const MAX_DEPTH: usize = 256;

#[derive(Clone, Default, Debug)]
pub struct Package { pub parts: BTreeMap<String, Vec<u8>> }

#[derive(Clone, Debug, PartialEq)]
pub struct Rel { pub id: String, pub kind: String, pub target: String, pub external: bool }

impl Package {
    pub fn open(path: &Path) -> Result<Package, String> {
        Self::from_bytes(std::fs::read(path).map_err(|e| format!("Could not open the file: {e}"))?)
    }
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Package, String> {
        let bad = |_| "This file is damaged or is not a supported Office file.".to_string();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(bad)?;
        let (mut parts, mut total) = (BTreeMap::new(), 0u64);
        for i in 0..zip.len() {
            let f = zip.by_index(i).map_err(bad)?;
            if f.is_dir() { continue; }
            let name = f.name().trim_start_matches('/').replace('\\', "/");
            let mut data = Vec::new();
            f.take(MAX_TOTAL - total + 1).read_to_end(&mut data).map_err(|e| format!("This file is damaged: {e}"))?;
            total += data.len() as u64;
            if total > MAX_TOTAL { return Err("This file is too large to open.".into()); }
            parts.insert(name, data);
        }
        Ok(Package { parts })
    }
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let fail = |e: zip::result::ZipError| format!("Could not save the file: {e}");
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        // Office expects the list of content types first.
        let first = "[Content_Types].xml";
        for name in std::iter::once(first).chain(self.parts.keys().map(String::as_str).filter(|n| *n != first)) {
            let Some(data) = self.parts.get(name) else { continue };
            zip.start_file(name, opt).map_err(fail)?;
            zip.write_all(data).map_err(|e| format!("Could not save the file: {e}"))?;
        }
        Ok(zip.finish().map_err(fail)?.into_inner())
    }
    pub fn save(&self, path: &Path) -> Result<(), String> { write_file(path, &self.to_bytes()?) }

    pub fn xml(&self, part: &str) -> Option<Result<Xml, String>> { self.parts.get(part).map(|b| Xml::parse(b)) }
    pub fn set_xml(&mut self, part: &str, x: &Xml) { self.parts.insert(part.into(), x.to_bytes()); }

    fn rels_path(part: &str) -> String {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") }
    }
    /// The relationships of a part ("" for the package itself). Targets are full part names.
    pub fn rels(&self, part: &str) -> Vec<Rel> {
        let Some(Ok(x)) = self.xml(&Self::rels_path(part)) else { return vec![] };
        x.elements().map(|r| {
            let external = r.attr("TargetMode") == Some("External");
            let t = r.attr("Target").unwrap_or("");
            Rel { id: r.attr("Id").unwrap_or("").into(), kind: r.attr("Type").unwrap_or("").into(), target: if external { t.into() } else { resolve(part, t) }, external }
        }).collect()
    }
    pub fn set_rels(&mut self, part: &str, rels: &[Rel]) {
        let mut x = Xml::new("Relationships").with("xmlns", "http://schemas.openxmlformats.org/package/2006/relationships");
        for r in rels {
            let mut e = Xml::new("Relationship").with("Id", &r.id).with("Type", &r.kind);
            e = if r.external { e.with("Target", &r.target).with("TargetMode", "External") } else { e.with("Target", &format!("/{}", r.target)) };
            x.push(e);
        }
        self.set_xml(&Self::rels_path(part), &x);
    }
    /// Adds a relationship, or returns the id of an equal one.
    pub fn add_rel(&mut self, part: &str, kind: &str, target: &str, external: bool) -> String {
        let mut rels = self.rels(part);
        if let Some(r) = rels.iter().find(|r| r.kind == kind && r.target == target && r.external == external) { return r.id.clone(); }
        let id = (1..).map(|i| format!("rId{i}")).find(|i| rels.iter().all(|r| r.id != *i)).unwrap();
        rels.push(Rel { id: id.clone(), kind: kind.into(), target: target.into(), external });
        self.set_rels(part, &rels);
        id
    }
    /// Records the content type of a part (needed for every new part whose extension has no default).
    pub fn set_type(&mut self, part: &str, kind: &str) { self.types("Override", "PartName", &format!("/{part}"), kind); }
    pub fn set_default_type(&mut self, extension: &str, kind: &str) { self.types("Default", "Extension", extension, kind); }
    fn types(&mut self, tag: &str, key: &str, value: &str, kind: &str) {
        let name = "[Content_Types].xml";
        let mut x = self.xml(name).and_then(Result::ok).unwrap_or_else(|| Xml::new("Types").with("xmlns", "http://schemas.openxmlformats.org/package/2006/content-types"));
        x.children.retain(|c| !matches!(c, Node::Element(e) if e.name == tag && e.attr(key).is_some_and(|v| v.eq_ignore_ascii_case(value))));
        let e = Xml::new(tag).with(key, value).with("ContentType", kind);
        if tag == "Default" { x.children.insert(0, Node::Element(e)); } else { x.push(e); }
        self.set_xml(name, &x);
    }
    pub fn free_name(&self, prefix: &str, suffix: &str) -> String { (1..).map(|i| format!("{prefix}{i}{suffix}")).find(|n| !self.parts.contains_key(n)).unwrap() }
}

/// Writes beside the target first, so a failure half way cannot destroy the old file.
pub fn write_file(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".saving");
    let tmp = Path::new(&tmp);
    let done = std::fs::write(tmp, data).and_then(|()| std::fs::rename(tmp, path));
    done.map_err(|e| { let _ = std::fs::remove_file(tmp); format!("Could not save the file: {e}") })
}

/// Turns a relative target such as "../media/a.png" into a full part name.
pub fn resolve(part: &str, target: &str) -> String {
    if let Some(t) = target.strip_prefix('/') { return t.into(); }
    let mut dir: Vec<&str> = part.split('/').collect();
    dir.pop();
    for s in target.split('/') { match s { ".." => { dir.pop(); } "." | "" => {} s => dir.push(s) } }
    dir.join("/")
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node { Element(Xml), Text(String) }
/// An XML element. Names keep their prefix, as in "w:p".
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Xml { pub name: String, pub attrs: Vec<(String, String)>, pub children: Vec<Node> }

impl Xml {
    pub fn new(name: &str) -> Xml { Xml { name: name.into(), ..Xml::default() } }
    pub fn with(mut self, k: &str, v: &str) -> Xml { self.set(k, v); self }
    pub fn child(mut self, x: Xml) -> Xml { self.push(x); self }
    pub fn text(mut self, t: &str) -> Xml { self.children.push(Node::Text(t.into())); self }
    pub fn push(&mut self, x: Xml) { self.children.push(Node::Element(x)); }
    pub fn attr(&self, k: &str) -> Option<&str> { self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str()) }
    pub fn set(&mut self, k: &str, v: &str) { match self.attrs.iter_mut().find(|a| a.0 == k) { Some(a) => a.1 = v.into(), None => self.attrs.push((k.into(), v.into())) } }
    pub fn unset(&mut self, k: &str) { self.attrs.retain(|a| a.0 != k); }
    pub fn elements(&self) -> impl Iterator<Item = &Xml> { self.children.iter().filter_map(|c| if let Node::Element(e) = c { Some(e) } else { None }) }
    pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut Xml> { self.children.iter_mut().filter_map(|c| if let Node::Element(e) = c { Some(e) } else { None }) }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Xml> { self.elements().filter(move |e| e.name == name) }
    pub fn get(&self, name: &str) -> Option<&Xml> { self.elements().find(|e| e.name == name) }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Xml> { self.elements_mut().find(|e| e.name == name) }
    /// Follows a path of names: at("p:cSld/p:spTree").
    pub fn at(&self, path: &str) -> Option<&Xml> { path.split('/').try_fold(self, |x, n| x.get(n)) }
    pub fn remove(&mut self, name: &str) { self.children.retain(|c| !matches!(c, Node::Element(e) if e.name == name)); }
    pub fn content(&self) -> String { self.children.iter().map(|c| match c { Node::Text(t) => t.clone(), Node::Element(e) => e.content() }).collect() }

    pub fn parse(bytes: &[u8]) -> Result<Xml, String> {
        let bad = |e: &dyn std::fmt::Display| format!("This file is damaged: {e}");
        let text = decode(bytes);
        let mut r = Reader::from_str(&text);
        let mut stack = vec![Xml::default()];
        let start = |e: &BytesStart| -> Result<Xml, String> {
            let mut x = Xml::new(&String::from_utf8_lossy(e.name().as_ref()));
            let attrs: Attributes = e.attributes();
            for a in attrs { let a = a.map_err(|e| bad(&e))?; x.attrs.push((String::from_utf8_lossy(a.key.as_ref()).into(), a.unescape_value().map_err(|e| bad(&e))?.into())); }
            Ok(x)
        };
        let add = |x: &mut Xml, t: &str| if let Some(Node::Text(s)) = x.children.last_mut() { s.push_str(t) } else { x.children.push(Node::Text(t.into())) };
        loop {
            let top = stack.len() - 1;
            match r.read_event().map_err(|e| bad(&e))? {
                Event::Start(e) => { if top >= MAX_DEPTH { return Err("This file is damaged: it is nested too deeply.".into()); } stack.push(start(&e)?); }
                Event::Empty(e) => { let x = start(&e)?; stack[top].push(x); }
                Event::End(_) => { if top == 0 { return Err(bad(&"unexpected end tag")); } let x = stack.pop().unwrap(); stack[top - 1].push(x); }
                Event::Text(t) => add(&mut stack[top], &t.decode().map_err(|e| bad(&e))?),
                Event::CData(t) => add(&mut stack[top], &String::from_utf8_lossy(&t)),
                Event::GeneralRef(g) => {
                    let s = if let Some(c) = g.resolve_char_ref().map_err(|e| bad(&e))? { c.to_string() }
                        else { match g.decode().map_err(|e| bad(&e))?.as_ref() { "amp" => "&", "lt" => "<", "gt" => ">", "quot" => "\"", "apos" => "'", _ => "" }.into() };
                    add(&mut stack[top], &s);
                }
                Event::Eof => break,
                _ => {}
            }
        }
        if stack.len() != 1 { return Err(bad(&"it ends too early")); }
        let root = stack.pop().unwrap();
        root.children.into_iter().find_map(|c| if let Node::Element(e) = c { Some(e) } else { None }).ok_or_else(|| bad(&"it is empty"))
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new(Vec::new());
        let _ = w.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), Some("yes"))));
        self.write(&mut w);
        w.into_inner()
    }
    fn write(&self, w: &mut Writer<Vec<u8>>) {
        let mut s = BytesStart::new(self.name.as_str());
        for (k, v) in &self.attrs { s.push_attribute((k.as_str(), clean(v).as_str())); }
        if self.children.is_empty() { let _ = w.write_event(Event::Empty(s)); return; }
        let _ = w.write_event(Event::Start(s));
        for c in &self.children { match c { Node::Element(e) => e.write(w), Node::Text(t) => { let _ = w.write_event(Event::Text(BytesText::new(&clean(t)))); } } }
        let _ = w.write_event(Event::End(BytesEnd::new(self.name.as_str())));
    }
}
/// XML cannot hold control characters; one pasted in would make the whole file unreadable.
fn clean(s: &str) -> String { s.chars().filter(|c| matches!(c, '\t' | '\n' | '\r') || (*c >= ' ' && !matches!(*c, '\u{fffe}' | '\u{ffff}'))).collect() }
fn decode(b: &[u8]) -> String {
    let wide = |b: &[u8], le: bool| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect::<Vec<_>>());
    match b { [0xff, 0xfe, r @ ..] => wide(r, true), [0xfe, 0xff, r @ ..] => wide(r, false), [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into(), _ => String::from_utf8_lossy(b).into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xml_round_trip() {
        let x = Xml::parse("<a x=\"1 &amp; 2\"><b/> t &lt;&#233; <c>z\u{1F600}</c></a>".as_bytes()).unwrap();
        assert_eq!((x.attr("x"), x.content().as_str()), (Some("1 & 2"), " t <é z\u{1F600}"));
        assert_eq!(Xml::parse(&x.to_bytes()).unwrap(), x);
        assert_eq!(Xml::parse(&Xml::new("a").text("x\u{1}y").to_bytes()).unwrap().content(), "xy");
        for bad in ["", "<a>", "</a>", "<a><b></a>", &"<a>".repeat(9999)] { assert!(Xml::parse(bad.as_bytes()).is_err()); }
    }
    #[test]
    fn package_round_trip() {
        let mut p = Package::default();
        p.set_type("word/document.xml", "x/y");
        p.parts.insert("word/document.xml".into(), b"<w/>".to_vec());
        p.parts.insert("word/media/a.png".into(), vec![1, 2, 3]);
        let id = p.add_rel("word/document.xml", "image", "word/media/a.png", false);
        assert_eq!(p.add_rel("word/document.xml", "image", "word/media/a.png", false), id);
        p.add_rel("word/document.xml", "link", "https://example.com/?a=1&b=2", true);
        let q = Package::from_bytes(p.to_bytes().unwrap()).unwrap();
        assert_eq!((q.parts.clone(), q.rels("word/document.xml")), (p.parts.clone(), p.rels("word/document.xml")));
        assert_eq!(resolve("ppt/slides/slide1.xml", "../media/a.png"), "ppt/media/a.png");
        assert!(Package::from_bytes(vec![1, 2]).is_err());
    }
}
