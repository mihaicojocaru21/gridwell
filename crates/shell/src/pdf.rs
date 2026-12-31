//! PDF files straight from the page as it would be printed, without the print window.
use std::path::{Path, PathBuf};
use std::{sync::mpsc, time::Duration};
use tauri::WebviewWindow;
use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR};

/// Writes what the window would print now. Page sizes come from the page's own @page rules.
pub fn save(win: &WebviewWindow, path: &Path) -> Result<(), String> {
    let (send, wait) = mpsc::channel::<Result<String, String>>();
    win.with_webview(move |w| {
        let fail = send.clone();
        let run = || unsafe {
            let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |code, json| { let _ = send.send(code.map(|_| json).map_err(|e| e.message())); Ok(()) }));
            let name = CoTaskMemPWSTR::from("Page.printToPDF");
            let how = CoTaskMemPWSTR::from(r#"{"preferCSSPageSize":true,"printBackground":true,"generateTaggedPDF":true,"generateDocumentOutline":true}"#);
            w.controller().CoreWebView2()?.CallDevToolsProtocolMethod(*name.as_ref().as_pcwstr(), *how.as_ref().as_pcwstr(), &done)
        };
        if let Err(e) = run() { let _ = fail.send(Err(e.message())); }
    }).map_err(|e| e.to_string())?;
    let json = wait.recv_timeout(Duration::from_secs(180)).map_err(|_| "Making the PDF took too long.".to_string())?.map_err(|e| format!("The PDF could not be made: {e}"))?;
    #[derive(serde::Deserialize)]
    struct Out { data: String }
    let out: Out = serde_json::from_str(&json).map_err(|e| format!("The PDF could not be made: {e}"))?;
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, out.data).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) { "The PDF could not be saved. If it is open in another program, close it there and try again.".into() } else { format!("The PDF could not be saved: {e}") })
}
/// `name` with .pdf in place of its ending, for the save window.
pub fn name(name: &str) -> String { format!("{}.pdf", name.rsplit_once('.').map_or(name, |n| n.0)) }
pub fn ending(p: PathBuf) -> PathBuf { if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { p } else { let mut s = p.into_os_string(); s.push(".pdf"); s.into() } }
