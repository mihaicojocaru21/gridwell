//! Protected sheets and workbooks: what stays allowed, and passwords as Excel keeps them.
use crate::extras::Task;
use crate::workbook::{Key, Rect, Workbook, MAX_COLS, MAX_ROWS};
use ooxml::Xml;
use serde::Serialize;
use std::collections::BTreeSet;

/// What a protected sheet can still allow, by the names in the file. The first ones are not allowed unless the file says so, the others are.
const SHUT: [&str; 11] = ["formatCells", "formatColumns", "formatRows", "insertColumns", "insertRows", "insertHyperlinks", "deleteColumns", "deleteRows", "sort", "autoFilter", "pivotTables"];
const OPEN: [&str; 4] = ["objects", "scenarios", "selectLockedCells", "selectUnlockedCells"];

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
pub struct Guard {
    pub allow: BTreeSet<String>,
    #[serde(skip)] pub(crate) secret: Secret,
}
/// The attributes that hold a password, or none.
pub(crate) type Secret = Vec<(String, String)>;

pub(crate) fn read(x: &Xml) -> Guard {
    let on = |k: &str, d: bool| x.attr(k).map_or(d, |v| v == "1" || v == "true");
    let allow = SHUT.iter().filter(|k| !on(k, true)).chain(OPEN.iter().filter(|k| !on(k, false))).map(|k| k.to_string()).collect();
    Guard { allow, secret: secret_of(x, "") }
}
pub(crate) fn write(g: &Guard) -> Xml {
    let mut x = Xml::new("sheetProtection");
    for (k, v) in &g.secret { x.set(k, v); }
    x.set("sheet", "1");
    for k in SHUT { if g.allow.contains(k) { x.set(k, "0"); } }
    for k in OPEN { if !g.allow.contains(k) { x.set(k, "1"); } }
    x
}
/// `kind` is workbook for the password of a workbook, or nothing for that of a sheet.
pub(crate) fn secret_of(x: &Xml, kind: &str) -> Secret {
    ["password", "algorithmName", "hashValue", "saltValue", "spinCount"].iter().filter_map(|k| {
        let full = if kind.is_empty() { k.to_string() } else { format!("{kind}{}{}", k[..1].to_uppercase(), &k[1..]) };
        Some((k.to_string(), x.attr(&full)?.to_string()))
    }).filter(|x| !x.1.is_empty()).collect()
}

const K: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc, 0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118, 0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2, 0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65, 0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5, 0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4, 0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df, 0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b, 0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30, 0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8, 0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3, 0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec, 0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178, 0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b, 0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c, 0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];
fn sha512(data: &[u8]) -> [u8; 64] {
    let mut h: [u64; 8] = [0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1, 0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 128 != 112 { m.push(0); }
    m.extend((data.len() as u128 * 8).to_be_bytes());
    for b in m.chunks(128) {
        let mut w = [0u64; 80];
        for i in 0..16 { w[i] = u64::from_be_bytes(b[i * 8..i * 8 + 8].try_into().unwrap()); }
        for i in 16..80 {
            let (x, y) = (w[i - 15], w[i - 2]);
            w[i] = w[i - 16].wrapping_add(x.rotate_right(1) ^ x.rotate_right(8) ^ (x >> 7)).wrapping_add(w[i - 7]).wrapping_add(y.rotate_right(19) ^ y.rotate_right(61) ^ (y >> 6));
        }
        let mut v = h;
        for i in 0..80 {
            let (a, e) = (v[0], v[4]);
            let s = v[7].wrapping_add(e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41)).wrapping_add((e & v[5]) ^ (!e & v[6])).wrapping_add(K[i]).wrapping_add(w[i]);
            let t = (a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39)).wrapping_add((a & v[1]) ^ (a & v[2]) ^ (v[1] & v[2]));
            v = [s.wrapping_add(t), v[0], v[1], v[2], v[3].wrapping_add(s), v[4], v[5], v[6]];
        }
        for (a, b) in h.iter_mut().zip(v) { *a = a.wrapping_add(b); }
    }
    let mut out = [0; 64];
    for (o, x) in out.chunks_mut(8).zip(h) { o.copy_from_slice(&x.to_be_bytes()); }
    out
}
const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn base64(b: &[u8]) -> String {
    b.chunks(3).flat_map(|c| { let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0)); (0..4).map(move |i| if i > c.len() { '=' } else { ABC[(n >> (18 - 6 * i) & 63) as usize] as char }) }).collect()
}
fn from_base64(s: &str) -> Vec<u8> {
    let v: Vec<u32> = s.bytes().filter_map(|b| ABC.iter().position(|x| *x == b).map(|i| i as u32)).collect();
    v.chunks(4).flat_map(|c| { let n = c.iter().enumerate().fold(0, |n, (i, x)| n | x << (18 - 6 * i)); (0..c.len().saturating_sub(1)).map(move |i| (n >> (16 - 8 * i)) as u8) }).collect()
}
fn hash(password: &str, salt: &[u8], spins: u32) -> String {
    let mut h = sha512(&[salt, &password.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()].concat());
    for i in 0..spins { let mut b = [0; 68]; b[..64].copy_from_slice(&h); b[64..].copy_from_slice(&i.to_le_bytes()); h = sha512(&b); }
    base64(&h)
}
/// The short form that older versions of Excel wrote.
fn short(password: &str) -> String {
    let b: Vec<u16> = password.chars().map(|c| if (c as u32) < 256 { c as u16 } else { 63 }).collect();
    let mut h = 0u16;
    for c in b.iter().rev() { h = (h >> 14 & 1) | (h << 1 & 0x7fff); h ^= c; }
    h = (h >> 14 & 1) | (h << 1 & 0x7fff);
    format!("{:X}", h ^ b.len() as u16 ^ 0xCE4B)
}
pub(crate) fn make_secret(password: &str) -> Secret {
    if password.is_empty() { return vec![]; }
    let seed = format!("{:?}{:?}", std::time::SystemTime::now(), std::time::Instant::now());
    let salt = &sha512(seed.as_bytes())[..16];
    [("algorithmName", "SHA-512".into()), ("hashValue", hash(password, salt, 100_000)), ("saltValue", base64(salt)), ("spinCount", "100000".into())].map(|(k, v): (&str, String)| (k.to_string(), v)).to_vec()
}
pub(crate) fn opens(s: &Secret, password: &str) -> Result<(), String> {
    let get = |k: &str| s.iter().find(|x| x.0 == k).map(|x| x.1.as_str());
    if s.is_empty() { return Ok(()); }
    let right = match (get("password"), get("hashValue")) {
        (_, Some(h)) => {
            if get("algorithmName") != Some("SHA-512") { return Err("This password is kept in a way that is not known here. Take the protection off in Excel.".into()); }
            hash(password, &from_base64(get("saltValue").unwrap_or("")), get("spinCount").and_then(|n| n.parse().ok()).unwrap_or(0)) == h
        }
        (Some(p), None) => p.trim_start_matches('0').eq_ignore_ascii_case(short(password).trim_start_matches('0')),
        _ => true,
    };
    if right { Ok(()) } else if password.is_empty() { Err("password".into()) } else { Err("That password is not right. Check capital letters and try again.".into()) }
}

const LOCKED: &str = "This cell is protected. To change it, choose Review, then Unprotect sheet.";
const SHEET: &str = "This sheet is protected. To change it, choose Review, then Unprotect sheet.";
impl Workbook {
    /// Whether these cells can be changed: the sheet is open, or all of them are unlocked.
    pub fn may_edit(&self, s: usize, a: Rect) -> Result<(), String> {
        if !self.is_protected(s) { return Ok(()); }
        let a = Rect { r1: a.r1.min(MAX_ROWS - 1), c1: a.c1.min(MAX_COLS - 1), ..a };
        a.check_size().map_err(|_| LOCKED.to_string())?;
        if a.keys(s).all(|k| self.cell(k).is_some_and(|x| x.fmt.unlocked)) { Ok(()) } else { Err(LOCKED.into()) }
    }
    /// Whether the protection of a sheet allows this, by its name in the file. An empty name is never allowed.
    pub fn may(&self, s: usize, what: &str) -> Result<(), String> { if !self.is_protected(s) || self.sheets[s].guard.allow.contains(what) { Ok(()) } else { Err(SHEET.into()) } }
    /// Whether these whole rows or columns can go: a locked cell with something in it holds them.
    pub fn may_drop(&self, s: usize, rows: bool, at: u32, n: u32) -> Result<(), String> {
        if !self.is_protected(s) { return Ok(()); }
        let end = at.saturating_add(n.max(1) - 1);
        let a = if rows { Rect { r0: at, r1: end.min(MAX_ROWS - 1), c0: 0, c1: MAX_COLS - 1 } } else { Rect { r0: 0, r1: MAX_ROWS - 1, c0: at, c1: end.min(MAX_COLS - 1) } };
        let mut held = false;
        self.sheets[s].each(a, &mut |_, _, x| held |= !x.fmt.unlocked && !x.input.is_empty());
        if held { Err("There are locked cells there, so they cannot be deleted while the sheet is protected.".into()) } else { Ok(()) }
    }
    /// The same for whole tasks.
    pub fn may_do(&self, s: usize, t: &Task) -> Result<(), String> {
        if matches!(t, Task::MoveSheet { .. } | Task::Conceal { .. } | Task::Duplicate) { self.may_arrange()?; }
        if !self.is_protected(s) { return Ok(()); }
        match t {
            Task::Protect { .. } | Task::ProtectBook { .. } | Task::MoveSheet { .. } | Task::Conceal { .. } | Task::TabColor { .. } | Task::Page { .. } | Task::Gridlines { .. } | Task::Headings { .. } | Task::SetName { .. } | Task::DeleteName { .. } | Task::Pivot { .. } | Task::PivotDetail { .. } | Task::Duplicate => Ok(()),
            Task::Widths { .. } | Task::HideCols { .. } | Task::Fit { rows: false, .. } => self.may(s, "formatColumns"),
            Task::Heights { .. } | Task::Fit { rows: true, .. } => self.may(s, "formatRows"),
            Task::Link { r, c, .. } => { self.may(s, "insertHyperlinks")?; self.may_edit(s, Rect { r0: *r, c0: *c, r1: *r, c1: *c }) }
            Task::SortBy { rect, .. } => { self.may(s, "sort")?; self.may_edit(s, *rect) }
            Task::FilterRule { .. } | Task::Slice { .. } => self.may(s, "autoFilter"),
            Task::SetPivot { .. } | Task::PivotField { .. } | Task::Refresh { .. } | Task::PivotGroup { .. } => self.may(s, "pivotTables"),
            Task::Note { .. } | Task::MovePicture { .. } | Task::DeletePicture { .. } | Task::SetShape { .. } | Task::DeleteShape { .. } => self.may(s, "objects"),
            Task::Clear { rect, what } if what == "contents" => self.may_edit(s, *rect),
            _ => self.may(s, ""),
        }
    }
    /// Whether sheets can be added, renamed, moved, hidden and deleted.
    pub fn may_arrange(&self) -> Result<(), String> { if self.shut.is_some() { Err("The workbook is protected, so its sheets cannot be changed. To change them, choose Review, then Unprotect workbook.".into()) } else { Ok(()) } }
    pub fn is_shut(&self) -> bool { self.shut.is_some() }

    pub(crate) fn protect(&mut self, s: usize, on: bool, allow: Option<BTreeSet<String>>, password: &str) -> Result<(), String> {
        let at: Key = (s, 0, 0);
        if !on { opens(&self.sheets[s].guard.secret, password)?; return self.restyle(at, |wb| { let x = wb.sheet_mut(s); (x.protected, x.guard) = (false, Guard::default()); Ok(()) }); }
        let allow = allow.unwrap_or_else(|| ["selectLockedCells", "selectUnlockedCells"].map(String::from).into()).into_iter().filter(|k| SHUT.contains(&k.as_str()) || OPEN.contains(&k.as_str())).collect();
        let secret = make_secret(password);
        self.restyle(at, |wb| { let x = wb.sheet_mut(s); (x.protected, x.guard) = (true, Guard { allow, secret }); Ok(()) })
    }
    pub(crate) fn protect_book(&mut self, on: bool, password: &str) -> Result<(), String> {
        if !on { if let Some(s) = &self.shut { opens(s, password)?; } }
        let new = on.then(|| make_secret(password));
        self.restyle((0, 0, 0), |wb| { wb.shut = new; Ok(()) })
    }
}
/// Brings the workbook's own protection up to date in its part.
pub(crate) fn write_shut(w: &mut Xml, shut: &Option<Secret>) {
    let now = w.get("workbookProtection").filter(|p| is_shut(p)).map(|p| secret_of(p, "workbook"));
    if now == *shut { return; }
    let mut x = w.get("workbookProtection").cloned().unwrap_or_else(|| Xml::new("workbookProtection"));
    for k in ["workbookPassword", "workbookAlgorithmName", "workbookHashValue", "workbookSaltValue", "workbookSpinCount", "lockStructure"] { x.unset(k); }
    w.remove("workbookProtection");
    if let Some(s) = shut { for (k, v) in s { x.set(&format!("workbook{}{}", k[..1].to_uppercase(), &k[1..]), v); } x.set("lockStructure", "1"); }
    if x.attrs.is_empty() { return; }
    let at = w.children.iter().rposition(|n| matches!(n, ooxml::Node::Element(e) if matches!(e.name.as_str(), "fileVersion" | "fileSharing" | "workbookPr"))).map_or(0, |i| i + 1);
    w.children.insert(at, ooxml::Node::Element(x));
}
pub(crate) fn is_shut(p: &Xml) -> bool { p.attr("lockStructure").is_some_and(|v| v == "1" || v == "true") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passwords() {
        assert_eq!(sha512(b"abc").iter().map(|b| format!("{b:02x}")).collect::<String>(), "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f");
        assert_eq!((from_base64(&base64(b"any carnal pleas")), base64(b"any")), (b"any carnal pleas".to_vec(), "YW55".into()));
        let s = make_secret("Straße 1");
        assert!(opens(&s, "Straße 1").is_ok() && opens(&s, "strasse").is_err());
        assert!(opens(&vec![("password".into(), short("test"))], "test").is_ok());
        assert_eq!(short("test"), "CBEB");
    }
}
