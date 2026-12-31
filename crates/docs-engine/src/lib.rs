//! Pagewell's document engine: .docx files to and from the document the window edits. It knows nothing about the user interface.
//!
//! The document is JSON (see `read`). Every place with formatting also carries the XML it came from in `raw`; saving starts from
//! that XML and changes only the properties that differ from it, so whatever Pagewell does not understand comes back out unchanged.
mod blank;
mod chart;
mod cites;
mod merge;
mod props;
mod read;
mod shapes;
mod write;

pub use merge::{detach, recipients};
pub use blank::blank;
pub use read::read;
pub use write::{has_macros, set_kind, write};

use ooxml::Package;

pub(crate) const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
pub(crate) const WML: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.";

/// The name of the main part, normally word/document.xml.
pub(crate) fn main_part(p: &Package) -> Result<String, String> {
    p.rels("").into_iter().find(|r| r.kind.ends_with("/officeDocument")).map(|r| r.target)
        .filter(|t| p.parts.contains_key(t)).ok_or_else(|| "This file does not contain a Word document.".into())
}
pub(crate) fn related(p: &Package, part: &str, kind: &str) -> Option<String> {
    p.rels(part).into_iter().find(|r| !r.external && r.kind.ends_with(kind) && p.parts.contains_key(&r.target)).map(|r| r.target)
}

/// The content type of a picture, judged by its bytes. None for formats a page cannot show.
pub fn picture_type(b: &[u8]) -> Option<(&'static str, &'static str)> {
    Some(match b {
        [0x89, b'P', b'N', b'G', ..] => ("image/png", "png"),
        [0xff, 0xd8, 0xff, ..] => ("image/jpeg", "jpeg"),
        [b'G', b'I', b'F', b'8', ..] => ("image/gif", "gif"),
        [b'B', b'M', ..] => ("image/bmp", "bmp"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => ("image/webp", "webp"),
        _ if b.starts_with(b"<svg") || b.starts_with(b"<?xml") && String::from_utf8_lossy(&b[..b.len().min(2000)]).contains("<svg") => ("image/svg+xml", "svg"),
        _ => return None,
    })
}
/// Stores a picture and returns the name the document refers to it by.
pub fn add_picture(p: &mut Package, bytes: Vec<u8>) -> Result<String, String> {
    let (kind, ext) = picture_type(&bytes).ok_or("Pagewell cannot use this kind of picture. Try PNG, JPEG, GIF, BMP, WebP or SVG.")?;
    if let Some((n, _)) = p.parts.iter().find(|(n, b)| n.starts_with("word/media/") && **b == bytes) { return Ok(n.clone()); }
    let used: Vec<&str> = p.parts.keys().filter_map(|n| n.strip_prefix("word/media/image")).filter_map(|n| n.split('.').next()).collect();
    let n = (1..).find(|i: &u32| !used.contains(&i.to_string().as_str())).unwrap_or(1);
    let name = format!("word/media/image{n}.{ext}");
    p.set_default_type(ext, kind);
    p.parts.insert(name.clone(), bytes);
    Ok(name)
}
