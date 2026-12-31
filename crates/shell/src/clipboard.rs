//! The Windows clipboard, for the forms a web page cannot reach.
use windows_sys::Win32::Foundation::{GlobalFree, HGLOBAL};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

struct Open;
impl Open {
    /// Another program can hold the clipboard for a moment, so this tries for half a second.
    fn new() -> Option<Open> {
        for _ in 0..25 {
            if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 { return Some(Open); }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        None
    }
}
impl Drop for Open { fn drop(&mut self) { unsafe { CloseClipboard() }; } }

const TEXT: u32 = 13;
fn id(name: &str) -> u32 {
    if name == "text" { return TEXT; }
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
}

pub fn read(name: &str) -> Option<Vec<u8>> {
    let kind = id(name);
    if kind == 0 || unsafe { IsClipboardFormatAvailable(kind) } == 0 { return None; }
    let _open = Open::new()?;
    // The memory belongs to the clipboard, so it is copied while the clipboard is open.
    unsafe {
        let h: HGLOBAL = GetClipboardData(kind);
        if h.is_null() { return None; }
        let (p, n) = (GlobalLock(h), GlobalSize(h));
        if p.is_null() { return None; }
        let out = std::slice::from_raw_parts(p as *const u8, n).to_vec();
        GlobalUnlock(h);
        Some(out)
    }
}

/// Replaces what is on the clipboard. "text" is ordinary text; other names are registered forms such as "HTML Format".
pub fn write(items: &[(&str, Vec<u8>)]) -> Result<(), String> {
    let busy = || "The clipboard is in use by another program. Try again.".to_string();
    let _open = Open::new().ok_or_else(busy)?;
    if unsafe { EmptyClipboard() } == 0 { return Err(busy()); }
    for (name, data) in items {
        // Every form ends in a zero, as programs expect of text.
        let bytes: Vec<u8> = if *name == "text" { String::from_utf8_lossy(data).encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() } else { data.iter().copied().chain([0]).collect() };
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            let p = if h.is_null() { h } else { GlobalLock(h) };
            if p.is_null() { return Err("There is not enough memory to copy that.".into()); }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
            GlobalUnlock(h);
            // On success Windows owns the memory.
            if SetClipboardData(id(name), h).is_null() { GlobalFree(h); return Err(busy()); }
        }
    }
    Ok(())
}

/// Adds the header that "HTML Format" needs, with the places of the parts in bytes.
pub fn html(fragment: &str) -> Vec<u8> {
    let head = |a: usize, b: usize, c: usize, d: usize| format!("Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\nEndFragment:{d:010}\r\n");
    let (open, close) = ("<html><body><!--StartFragment-->", "<!--EndFragment--></body></html>");
    let a = head(0, 0, 0, 0).len();
    let c = a + open.len();
    let d = c + fragment.len();
    (head(a, d + close.len(), c, d) + open + fragment + close).into_bytes()
}

/// What the Paste buttons use. Reading the clipboard in the page would make WebView ask the user for leave first.
#[derive(serde::Serialize, Default)]
pub struct Held { pub text: String, pub html: String, /** A PNG picture, in base 64. */ pub png: String }
pub fn held() -> Held {
    let text = read("text").map(|b| { let w: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&w) }).unwrap_or_default();
    let html = read("HTML Format").and_then(|b| {
        let s = String::from_utf8_lossy(&b).into_owned();
        // The styles of Office's tables stand before the fragment, so the whole page is handed over.
        let start = s.find("<html").or_else(|| s.find("<HTML")).or_else(|| s.find('<'))?;
        Some(s[start..].trim_end_matches('\0').to_string())
    }).unwrap_or_default();
    Held { text, html, png: read("PNG").map(|b| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b)).unwrap_or_default() }
}
