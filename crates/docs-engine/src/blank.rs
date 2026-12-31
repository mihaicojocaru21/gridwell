//! The package behind a new document: the styles, theme and settings a person expects from a word processor.
use crate::{REL, WML};
use ooxml::Package;

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

fn style(kind: &str, id: &str, name: &str, more: &str) -> String { format!(r#"<w:style w:type="{kind}" w:styleId="{id}"><w:name w:val="{name}"/>{more}</w:style>"#) }
fn heading(n: usize, size: u32, before: u32, extra: &str) -> String {
    style("paragraph", &format!("Heading{n}"), &format!("heading {n}"), &format!(r#"<w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="{before}" w:after="80"/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi" w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/>{extra}<w:sz w:val="{size}"/><w:szCs w:val="{size}"/></w:rPr>"#, n - 1))
}
fn styles() -> String {
    let mut s = format!(r#"{HEAD}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi" w:eastAsiaTheme="minorEastAsia" w:cstheme="minorBidi"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-GB" w:eastAsia="en-US" w:bidi="ar-SA"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>"#);
    s += r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style><w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style><w:style w:type="numbering" w:default="1" w:styleId="NoList"><w:name w:val="No List"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#;
    let next = r#"<w:basedOn w:val="Normal"/><w:next w:val="Normal"/>"#;
    let major = r#"<w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi" w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/>"#;
    s += &style("paragraph", "NoSpacing", "No Spacing", r#"<w:uiPriority w:val="1"/><w:qFormat/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#);
    let c = r#"<w:color w:val="0B6370"/>"#;
    s += &heading(1, 36, 360, c);
    s += &heading(2, 28, 280, c);
    s += &heading(3, 24, 240, c);
    s += &heading(4, 22, 200, r#"<w:b/><w:bCs/><w:color w:val="3A4A4D"/>"#);
    s += &heading(5, 22, 160, r#"<w:color w:val="3A4A4D"/>"#);
    s += &heading(6, 22, 160, r#"<w:i/><w:iCs/><w:color w:val="5A6A6D"/>"#);
    s += &style("paragraph", "Title", "Title", &format!(r#"{next}<w:uiPriority w:val="10"/><w:qFormat/><w:pPr><w:spacing w:after="80" w:line="240" w:lineRule="auto"/><w:contextualSpacing/></w:pPr><w:rPr>{major}<w:spacing w:val="-10"/><w:kern w:val="28"/><w:sz w:val="56"/><w:szCs w:val="56"/></w:rPr>"#));
    s += &style("paragraph", "Subtitle", "Subtitle", &format!(r#"{next}<w:uiPriority w:val="11"/><w:qFormat/><w:rPr><w:color w:val="5A6A6D"/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr>"#));
    s += &style("paragraph", "Quote", "Quote", &format!(r#"{next}<w:uiPriority w:val="29"/><w:qFormat/><w:pPr><w:spacing w:before="160"/><w:ind w:left="720" w:right="720"/></w:pPr><w:rPr><w:i/><w:iCs/><w:color w:val="404B4D"/></w:rPr>"#));
    s += &style("paragraph", "IntenseQuote", "Intense Quote", &format!(r#"{next}<w:uiPriority w:val="30"/><w:qFormat/><w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="10" w:color="0B6370"/><w:bottom w:val="single" w:sz="4" w:space="10" w:color="0B6370"/></w:pBdr><w:spacing w:before="360" w:after="360"/><w:ind w:left="864" w:right="864"/><w:jc w:val="center"/></w:pPr><w:rPr><w:i/><w:iCs/><w:color w:val="0B6370"/></w:rPr>"#));
    s += &style("paragraph", "ListParagraph", "List Paragraph", r#"<w:basedOn w:val="Normal"/><w:uiPriority w:val="34"/><w:qFormat/><w:pPr><w:ind w:left="720"/><w:contextualSpacing/></w:pPr>"#);
    s += r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="F1F3F3"/><w:spacing w:after="0" w:line="264" w:lineRule="auto"/></w:pPr><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:cs="Consolas"/><w:noProof/><w:sz w:val="19"/><w:szCs w:val="19"/></w:rPr></w:style>"#;
    s += &style("paragraph", "Caption", "caption", &format!(r#"{next}<w:uiPriority w:val="35"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:spacing w:after="200" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:i/><w:iCs/><w:color w:val="3A4A4D"/><w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#));
    for (id, name, pos) in [("Header", "header", 0), ("Footer", "footer", 0)] { let _ = pos; s += &style("paragraph", id, name, r#"<w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:tabs><w:tab w:val="center" w:pos="4513"/><w:tab w:val="right" w:pos="9026"/></w:tabs><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#); }
    s += &style("paragraph", "FootnoteText", "footnote text", r#"<w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>"#);
    s += &style("paragraph", "EndnoteText", "endnote text", r#"<w:basedOn w:val="Normal"/><w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>"#);
    s += &style("paragraph", "TOCHeading", "TOC Heading", r#"<w:basedOn w:val="Heading1"/><w:next w:val="Normal"/><w:uiPriority w:val="39"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:outlineLvl w:val="9"/></w:pPr>"#);
    for n in 1..=3 { s += &style("paragraph", &format!("TOC{n}"), &format!("toc {n}"), &format!(r#"{next}<w:uiPriority w:val="39"/><w:unhideWhenUsed/><w:pPr><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9016"/></w:tabs><w:spacing w:after="100"/><w:ind w:left="{}"/></w:pPr>"#, (n - 1) * 220)); }
    for (id, name, rpr, extra) in [
        ("Strong", "Strong", "<w:b/><w:bCs/>", "<w:qFormat/>"), ("Emphasis", "Emphasis", "<w:i/><w:iCs/>", "<w:qFormat/>"), ("SubtleReference", "Subtle Reference", r#"<w:smallCaps/><w:color w:val="5A6A6D"/>"#, "<w:qFormat/>"),
        ("Hyperlink", "Hyperlink", r#"<w:color w:val="0B5CAD"/><w:u w:val="single"/>"#, "<w:unhideWhenUsed/>"), ("FootnoteReference", "footnote reference", r#"<w:vertAlign w:val="superscript"/>"#, "<w:unhideWhenUsed/>"), ("EndnoteReference", "endnote reference", r#"<w:vertAlign w:val="superscript"/>"#, "<w:unhideWhenUsed/>"),
    ] { s += &style("character", id, name, &format!(r#"<w:basedOn w:val="DefaultParagraphFont"/><w:uiPriority w:val="99"/>{extra}<w:rPr>{rpr}</w:rPr>"#)); }
    let grid: String = ["top", "left", "bottom", "right", "insideH", "insideV"].map(|b| format!(r#"<w:{b} w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#)).concat();
    s += &style("table", "TableGrid", "Table Grid", &format!(r#"<w:basedOn w:val="TableNormal"/><w:uiPriority w:val="39"/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:tblPr><w:tblBorders>{grid}</w:tblBorders></w:tblPr>"#));
    s + "</w:styles>"
}
fn theme() -> String {
    let c = |n: &str, v: &str| format!(r#"<a:{n}><a:srgbClr val="{v}"/></a:{n}>"#);
    let colors: String = [("dk1", "1B1B1B"), ("lt1", "FFFFFF"), ("dk2", "334148"), ("lt2", "E8E6DF"), ("accent1", "0B6370"), ("accent2", "C4622D"), ("accent3", "6B8F3C"), ("accent4", "C99A1C"), ("accent5", "8A4F7D"), ("accent6", "2F6F8F"), ("hlink", "0B5CAD"), ("folHlink", "6C3F99")].map(|(n, v)| c(n, v)).concat();
    let font = |tag: &str, name: &str| format!(r#"<a:{tag}><a:latin typeface="{name}"/><a:ea typeface=""/><a:cs typeface=""/></a:{tag}>"#);
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let line = format!(r#"<a:ln w="6350">{fill}</a:ln>"#);
    let fx = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    format!(r#"{HEAD}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Pagewell"><a:themeElements><a:clrScheme name="Pagewell">{colors}</a:clrScheme><a:fontScheme name="Pagewell">{}{}</a:fontScheme><a:fmtScheme name="Office"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{line}{line}{line}</a:lnStyleLst><a:effectStyleLst>{fx}{fx}{fx}</a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#, font("majorFont", "Calibri"), font("minorFont", "Calibri"))
}

pub fn blank() -> Package {
    let mut p = Package::default();
    p.set_default_type("rels", "application/vnd.openxmlformats-package.relationships+xml");
    p.set_default_type("xml", "application/xml");
    let mut add = |name: &str, kind: &str, rel: &str, from: &str, body: String| { p.parts.insert(name.into(), body.into_bytes()); p.set_type(name, kind); p.add_rel(from, rel, name, false); };
    let doc = "word/document.xml";
    add(doc, &format!("{WML}document.main+xml"), &format!("{REL}officeDocument"), "", format!(r#"{HEAD}<w:document {NS}><w:body><w:p/><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="709" w:footer="709" w:gutter="0"/><w:cols w:space="708"/></w:sectPr></w:body></w:document>"#));
    add("word/styles.xml", &format!("{WML}styles+xml"), &format!("{REL}styles"), doc, styles());
    add("word/settings.xml", &format!("{WML}settings+xml"), &format!("{REL}settings"), doc, format!(r#"{HEAD}<w:settings {NS}><w:zoom w:percent="100"/><w:defaultTabStop w:val="720"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat><w:themeFontLang w:val="en-GB"/><w:decimalSymbol w:val="."/><w:listSeparator w:val=","/></w:settings>"#));
    add("word/theme/theme1.xml", "application/vnd.openxmlformats-officedocument.theme+xml", &format!("{REL}theme"), doc, theme());
    add("docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml", "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties", "", format!(r#"{HEAD}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title></dc:title><dc:creator></dc:creator><dcterms:modified xsi:type="dcterms:W3CDTF">2026-01-01T00:00:00Z</dcterms:modified></cp:coreProperties>"#));
    add("docProps/app.xml", "application/vnd.openxmlformats-officedocument.extended-properties+xml", &format!("{REL}extended-properties"), "", format!(r#"{HEAD}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>Pagewell</Application></Properties>"#));
    p
}
