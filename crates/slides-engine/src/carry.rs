//! Taking copied objects from one presentation to another, with the pictures, sounds and charts they use.
use crate::Package;
use std::collections::BTreeMap;

const PAGES: [&str; 5] = ["ppt/slides/", "ppt/slideLayouts/", "ppt/slideMasters/", "ppt/notesSlides/", "ppt/theme/"];
fn carried(part: &str) -> bool { part.starts_with("ppt/") && !part.contains("/_rels/") && part.matches('/').count() > 1 && !PAGES.iter().any(|p| part.starts_with(p)) }

fn kind(pkg: &Package, part: &str) -> Option<String> {
    let types = pkg.xml("[Content_Types].xml")?.ok()?;
    let ext = part.rsplit('.').next()?;
    let own = types.all("Override").find(|o| o.attr("PartName").is_some_and(|n| n.trim_start_matches('/').eq_ignore_ascii_case(part)));
    own.or(types.all("Default").find(|d| d.attr("Extension").is_some_and(|e| e.eq_ignore_ascii_case(ext))))?.attr("ContentType").map(String::from)
}

/// Copies `parts` and everything they point at from one package to another. Returns the new name of each.
fn bring(from: &Package, to: &mut Package, parts: Vec<String>) -> BTreeMap<String, String> {
    let (mut names, mut todo) = (BTreeMap::new(), parts);
    let mut order = vec![];
    while let Some(p) = todo.pop() {
        if names.contains_key(&p) || !carried(&p) { continue; }
        let Some(data) = from.parts.get(&p) else { continue };
        let rels = from.rels(&p);
        // The same picture is not stored twice.
        let same = rels.is_empty().then(|| to.parts.iter().find(|(n, d)| *d == data && n.rsplit('.').next() == p.rsplit('.').next()).map(|(n, _)| n.clone())).flatten();
        let name = same.unwrap_or_else(|| {
            if !to.parts.contains_key(&p) { return p.clone(); }
            let (stem, ext) = p.rsplit_once('.').unwrap_or((&p, "bin"));
            to.free_name(stem.trim_end_matches(|c: char| c.is_ascii_digit()), &format!(".{ext}"))
        });
        if !to.parts.contains_key(&name) {
            to.parts.insert(name.clone(), data.clone());
            if let Some(k) = kind(from, &p) { to.set_type(&name, &k); }
        }
        todo.extend(rels.iter().filter(|r| !r.external).map(|r| r.target.clone()));
        names.insert(p.clone(), name);
        order.push((p, rels));
    }
    for (p, rels) in order {
        if rels.is_empty() { continue; }
        let rels: Vec<_> = rels.into_iter().filter_map(|mut r| { if !r.external { r.target = names.get(&r.target)?.clone(); } Some(r) }).collect();
        to.set_rels(&names[&p], &rels);
    }
    names
}

/// The parts that copied objects (as JSON) use, in a small package of their own.
pub fn pack(base: &Package, data: &str) -> Package {
    let mut out = Package::default();
    let used = base.parts.keys().filter(|p| carried(p) && data.contains(p.as_str())).cloned().collect();
    bring(base, &mut out, used);
    out
}
/// Adds such parts to a presentation and returns the JSON with their new names.
pub fn unpack(base: &mut Package, from: &Package, data: &str) -> String {
    let names = bring(from, base, from.parts.keys().cloned().collect());
    // Two steps, so that a new name is never taken for an old one.
    let mut s = data.to_string();
    for (i, old) in names.keys().enumerate() { s = s.replace(old.as_str(), &format!("\u{1}{i}\u{1}")); }
    for (i, new) in names.values().enumerate() { s = s.replace(&format!("\u{1}{i}\u{1}"), new); }
    s
}
