//! Printing without the browser's own window: which printers there are, and sending the page to one.
use std::{ptr::null, sync::mpsc, time::Duration};
use tauri::WebviewWindow;
use webview2_com::{CoTaskMemPWSTR, Microsoft::Web::WebView2::Win32::*, PrintCompletedHandler};
use windows_core::Interface;
use windows_sys::Win32::Graphics::Printing::{EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W};

#[derive(serde::Serialize)]
pub struct Printers { names: Vec<String>, usual: Option<String> }

#[derive(serde::Deserialize)]
pub struct Job { printer: String, #[serde(default = "one")] copies: i32, #[serde(default)] pages: String, #[serde(default)] landscape: bool, #[serde(default)] grey: bool, #[serde(default)] sides: String }
fn one() -> i32 { 1 }

pub fn printers() -> Printers {
    let mut names = Vec::new();
    unsafe {
        let (mut need, mut n, kinds) = (0, 0, PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS);
        EnumPrintersW(kinds, null(), 4, std::ptr::null_mut(), 0, &mut need, &mut n);
        // u64 so that the records are aligned.
        let mut buf = vec![0u64; need as usize / 8 + 1];
        if need > 0 && EnumPrintersW(kinds, null(), 4, buf.as_mut_ptr().cast(), need, &mut need, &mut n) != 0 {
            for p in std::slice::from_raw_parts(buf.as_ptr().cast::<PRINTER_INFO_4W>(), n as usize) { names.push(wide(p.pPrinterName)); }
        }
        names.sort_by_key(|n| n.to_lowercase());
        let mut len = 0;
        GetDefaultPrinterW(std::ptr::null_mut(), &mut len);
        let mut s = vec![0u16; len as usize + 1];
        let usual = (len > 0 && GetDefaultPrinterW(s.as_mut_ptr(), &mut len) != 0).then(|| wide(s.as_ptr()));
        Printers { names, usual }
    }
}
unsafe fn wide(p: *const u16) -> String { unsafe { let mut n = 0; while *p.add(n) != 0 { n += 1; } String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) } }

/// Prints what the window would print now, and waits until the printer has it.
pub fn print(win: &WebviewWindow, job: Job) -> Result<(), String> {
    let (send, wait) = mpsc::channel::<Result<(), String>>();
    win.with_webview(move |w| {
        let fail = send.clone();
        let run = || -> windows_core::Result<()> { unsafe {
            let set = w.environment().cast::<ICoreWebView2Environment6>()?.CreatePrintSettings()?;
            set.SetOrientation(if job.landscape { COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE } else { COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT })?;
            set.SetMarginTop(0.0)?; set.SetMarginBottom(0.0)?; set.SetMarginLeft(0.0)?; set.SetMarginRight(0.0)?;
            set.SetShouldPrintBackgrounds(true)?; set.SetShouldPrintHeaderAndFooter(false)?;
            let more = set.cast::<ICoreWebView2PrintSettings2>()?;
            more.SetPrinterName(*CoTaskMemPWSTR::from(job.printer.as_str()).as_ref().as_pcwstr())?;
            more.SetCopies(job.copies.clamp(1, 999))?;
            more.SetCollation(COREWEBVIEW2_PRINT_COLLATION_COLLATED)?;
            if !job.pages.is_empty() { more.SetPageRanges(*CoTaskMemPWSTR::from(job.pages.as_str()).as_ref().as_pcwstr())?; }
            if job.grey { more.SetColorMode(COREWEBVIEW2_PRINT_COLOR_MODE_GRAYSCALE)?; }
            match job.sides.as_str() { "one" => more.SetDuplex(COREWEBVIEW2_PRINT_DUPLEX_ONE_SIDED)?, "long" => more.SetDuplex(COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_LONG_EDGE)?, "short" => more.SetDuplex(COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_SHORT_EDGE)?, _ => {} }
            let done = PrintCompletedHandler::create(Box::new(move |code, status| {
                let _ = send.send(match (code, status) {
                    (Err(e), _) => Err(format!("The printer could not be used: {}", e.message())),
                    (_, COREWEBVIEW2_PRINT_STATUS_SUCCEEDED) => Ok(()),
                    (_, COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE) => Err("That printer is not available. Check that it is on and connected.".into()),
                    _ => Err("Printing did not finish.".into()),
                });
                Ok(())
            }));
            w.controller().CoreWebView2()?.cast::<ICoreWebView2_16>()?.Print(&set, &done)
        } };
        if let Err(e) = run() { let _ = fail.send(Err(format!("Printing could not start: {}", e.message()))); }
    }).map_err(|e| e.to_string())?;
    wait.recv_timeout(Duration::from_secs(900)).map_err(|_| "The printer did not answer.".to_string())?
}

/// The web view paints paper that the page does not cover in the window's colour. It is white while printing.
pub fn paper(win: &WebviewWindow, on: bool) -> Result<(), String> {
    static WINDOW: std::sync::Mutex<Option<COREWEBVIEW2_COLOR>> = std::sync::Mutex::new(None);
    win.with_webview(move |w| unsafe {
        let Ok(c) = w.controller().cast::<ICoreWebView2Controller2>() else { return };
        let mut kept = WINDOW.lock().unwrap_or_else(|e| e.into_inner());
        if on {
            let mut was = COREWEBVIEW2_COLOR::default();
            if kept.is_none() && c.DefaultBackgroundColor(&mut was).is_ok() { *kept = Some(was); }
            let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 255, G: 255, B: 255 });
        } else if let Some(was) = kept.take() { let _ = c.SetDefaultBackgroundColor(was); }
    }).map_err(|e| e.to_string())
}
