//! Slidewell's document engine: the model and .pptx files. It knows nothing about the user interface.
//!
//! The window edits the model as JSON. Every element keeps the XML it was read from in `raw`; saving starts from
//! that XML and changes only the properties that differ, so whatever the model does not describe stays in the file.
pub mod carry;
mod chart;
pub mod layouts;
mod comments;
mod model;
mod read;
mod smart;
mod effects;
mod timing;
mod write;
pub use model::*;
pub use read::open;
pub use write::write;
pub use ooxml::Package;

pub(crate) const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
pub(crate) const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub(crate) const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(crate) const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
pub(crate) const NS_C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
pub(crate) const NS_A14: &str = "http://schemas.microsoft.com/office/drawing/2010/main";
pub(crate) const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
pub(crate) const NS_P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";

/// Adds a picture, sound or film to the package and returns its part name.
pub fn add_media(pkg: &mut Package, ext: &str, data: Vec<u8>) -> Result<String, String> {
    let ext = ext.to_ascii_lowercase();
    let kind = match ext.as_str() {
        "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "svg" => "image/svg+xml", "bmp" => "image/bmp", "webp" => "image/webp",
        "mp4" | "m4v" => "video/mp4", "webm" => "video/webm", "mp3" => "audio/mpeg", "wav" => "audio/wav", "m4a" => "audio/mp4",
        _ => return Err(format!("Slidewell cannot insert .{ext} files. Use PNG, JPEG, GIF, SVG, MP4 or MP3.")),
    };
    if let Some(n) = pkg.parts.iter().find(|(n, d)| n.starts_with("ppt/media/") && n.ends_with(&format!(".{ext}")) && **d == data) { return Ok(n.0.clone()); }
    let name = pkg.free_name("ppt/media/image", &format!(".{ext}"));
    pkg.set_default_type(&ext, kind);
    pkg.parts.insert(name.clone(), data);
    Ok(name)
}
/// The smallest package PowerPoint accepts; masters, layouts and slides are written into it from the model.
pub fn blank() -> Package {
    let mut p = Package::default();
    let d = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let mut add = |n: &str, t: &str, x: String| { p.parts.insert(n.into(), format!("{d}{x}").into_bytes()); p.set_type(n, t); };
    let app = "application/vnd.openxmlformats-officedocument";
    let ns = format!(r#"xmlns:a="{NS_A}" xmlns:r="{NS_R}" xmlns:p="{NS_P}""#);
    add("ppt/presentation.xml", &format!("{app}.presentationml.presentation.main+xml"), format!(r#"<p:presentation {ns} saveSubsetFonts="1"><p:sldMasterIdLst/><p:sldIdLst/><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#));
    add("ppt/presProps.xml", &format!("{app}.presentationml.presProps+xml"), format!("<p:presentationPr {ns}/>"));
    add("ppt/viewProps.xml", &format!("{app}.presentationml.viewProps+xml"), format!("<p:viewPr {ns}/>"));
    add("ppt/tableStyles.xml", &format!("{app}.presentationml.tableStyles+xml"), format!(r#"<a:tblStyleLst xmlns:a="{NS_A}" def="{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}"/>"#));
    add("docProps/app.xml", &format!("{app}.extended-properties+xml"), r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Slidewell</Application></Properties>"#.into());
    add("docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml", r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title/></cp:coreProperties>"#.into());
    p.set_default_type("rels", "application/vnd.openxmlformats-package.relationships+xml");
    p.set_default_type("xml", "application/xml");
    p.add_rel("", &format!("{REL}officeDocument"), "ppt/presentation.xml", false);
    p.add_rel("", "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties", "docProps/core.xml", false);
    p.add_rel("", &format!("{REL}extended-properties"), "docProps/app.xml", false);
    for n in ["presProps", "viewProps", "tableStyles"] { p.add_rel("ppt/presentation.xml", &format!("{REL}{n}"), &format!("ppt/{n}.xml"), false); }
    p
}
