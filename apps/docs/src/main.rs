#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The desktop shell: connects the window to the engine and handles files.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ooxml::Package;
use pagewell_engine as engine;
use serde::Serialize;
use serde_json::Value;
use std::{path::{Path, PathBuf}, sync::{Mutex, MutexGuard}};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

/// The window owns the document while it is edited; here is the package it came from, which holds the pictures and all unknown parts.
struct Doc { base: Package, path: Option<PathBuf>, name: String, dirty: bool, leaving: bool }
struct Shared(Mutex<Doc>);
impl Shared {
    // A panic in one command must not lock the user out of their work.
    fn lock(&self) -> MutexGuard<'_, Doc> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
}
type Doc_<'a> = State<'a, Shared>;

#[derive(Serialize)]
struct Opened { doc: Option<Value>, text: Option<String>, kind: String, name: String, saved: bool, macros: bool }
#[derive(Serialize)]
struct Start { recent: Vec<shell::Recent>, rescues: Vec<shell::Rescue>, file: Option<PathBuf>, user: String, fresh: Option<String> }

fn title(win: &WebviewWindow, d: &Doc) { let _ = win.set_title(&format!("{}{} - Pagewell", if d.dirty { "*" } else { "" }, d.name)); }
fn stem(name: &str) -> &str { name.rsplit_once('.').map_or(name, |n| n.0) }
fn file_name(p: &Path) -> String { p.file_name().map_or("Document".into(), |n| n.to_string_lossy().into_owned()) }
fn ext(p: &Path) -> String { p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase()) }

#[tauri::command(async)]
fn start(app: AppHandle) -> Start {
    Start { recent: shell::recent(&app), rescues: shell::rescues(&app), file: shell::file_argument(), user: std::env::var("USERNAME").unwrap_or("Author".into()), fresh: fresh().map(|f| f.1) }
}
#[tauri::command(async)]
fn recent(app: AppHandle) -> Vec<shell::Recent> { shell::recent(&app) }

/// The new document another copy of the app made for this one, and its name.
fn fresh() -> Option<(PathBuf, String)> {
    let a: Vec<_> = std::env::args_os().skip(1).take(3).collect();
    (a.len() == 3 && a[1] == "--new").then(|| (PathBuf::from(&a[0]), a[2].to_string_lossy().into_owned()))
}
fn load(path: &Path) -> Result<Package, String> { guard("opening the file", || Package::open(path)) }
/// Marks for the pictures of a file: two pictures with the same mark are the same picture.
fn marks(p: &Package) -> std::collections::BTreeMap<String, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    p.parts.iter().filter(|(_, b)| engine::picture_type(b).is_some()).map(|(n, b)| { let mut h = DefaultHasher::new(); b.hash(&mut h); (n.clone(), format!("{:x}", h.finish())) }).collect()
}
#[derive(Serialize)]
struct Other { path: Option<PathBuf>, name: String, doc: Option<Value>, pics: std::collections::BTreeMap<String, String> }
#[tauri::command(async)]
fn pick_file(win: WebviewWindow, label: String, kinds: Vec<String>) -> Option<PathBuf> {
    let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
    win.dialog().file().set_parent(&win).add_filter(label, &kinds).blocking_pick_file()?.into_path().ok()
}
/// Reads a document beside the open one. Without a path it is about the open one, whose text the window has.
#[tauri::command(async)]
fn other_file(state: Doc_, path: Option<PathBuf>) -> Result<Other, String> {
    let Some(path) = path else { let d = state.lock(); return Ok(Other { path: None, name: d.name.clone(), doc: None, pics: marks(&d.base) }) };
    let p = load(&path)?;
    let doc = guard("opening the file", || engine::read(&p))?;
    Ok(Other { name: file_name(&path), path: Some(path), doc: Some(doc), pics: marks(&p) })
}
/// The columns and rows of a list of recipients.
#[tauri::command(async)]
fn recipients(path: PathBuf) -> Result<Value, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("The list could not be opened: {e}"))?;
    guard("opening the list", || engine::recipients(bytes))
}
/// Opens a document that was made here in a window of its own, unsaved. It starts from the package at `base` (or the open one);
/// pictures named `other:…` come from the package at `other`.
#[tauri::command(async)]
fn open_made(app: AppHandle, state: Doc_, mut doc: Value, name: String, base: Option<PathBuf>, other: Option<PathBuf>, merged: Option<bool>) -> Result<(), String> {
    let get = |p: Option<PathBuf>| match p { Some(p) => load(&p), None => Ok(state.lock().base.clone()) };
    let (mut base, other) = (get(base)?, get(other)?);
    fn bring(v: &mut Value, base: &mut Package, other: &Package) -> Result<(), String> {
        match v {
            Value::Array(a) => for v in a { bring(v, base, other)?; },
            Value::Object(o) => {
                if let Some(n) = o.get("src").and_then(|s| s.as_str()).and_then(|s| s.strip_prefix("other:")) {
                    let b = other.parts.get(n).ok_or("A picture of the other document is missing.")?.clone();
                    let n = engine::add_picture(base, b)?;
                    o.insert("src".into(), n.into());
                }
                for v in o.values_mut() { bring(v, base, other)?; }
            }
            _ => {}
        }
        Ok(())
    }
    bring(&mut doc, &mut base, &other)?;
    if merged == Some(true) { engine::detach(&mut base)?; }
    let bytes = package(&base, &doc, "docx")?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let file = shell::data(&app, &format!("made-{}-{stamp}.docx", std::process::id())).ok_or("There is no place for the new document.")?;
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg(&file).args(["--new", &name]).spawn().map(|_| ()).map_err(|e| { let _ = std::fs::remove_file(&file); format!("The new document could not be opened: {e}") })
}

/// Puts a window over the left or right half of its screen.
fn half(win: &WebviewWindow, right: bool) -> tauri::Result<()> {
    let Some(m) = win.current_monitor()? else { return Ok(()) };
    let a = *m.work_area();
    win.unmaximize()?;
    // The frame Windows adds around the page counts too.
    let (out, page) = (win.outer_size()?, win.inner_size()?);
    let (dw, dh) = (out.width - page.width, out.height - page.height);
    let w = a.size.width / 2;
    win.set_size(tauri::PhysicalSize::new(w.saturating_sub(dw), a.size.height.saturating_sub(dh)))?;
    win.set_position(tauri::PhysicalPosition::new(a.position.x + if right { w as i32 } else { 0 }, a.position.y))
}
/// Opens a document, or an empty one, in a window of its own; `beside` puts the two windows side by side.
#[tauri::command(async)]
fn open_window(win: WebviewWindow, path: Option<PathBuf>, beside: bool) -> Result<(), String> {
    let mut c = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    if let Some(p) = path { c.arg(p); }
    if beside { c.arg("--beside"); half(&win, false).map_err(|e| e.to_string())?; }
    c.spawn().map(|_| ()).map_err(|e| format!("The new window could not be opened: {e}"))
}

/// Starts over from the blank package. Templates are filled in by the window.
#[tauri::command(async)]
fn new_doc(app: AppHandle, win: WebviewWindow, doc: Doc_, name: String) -> Result<Opened, String> {
    let base = engine::blank();
    let v = engine::read(&base)?;
    let mut d = doc.lock();
    shell::drop_rescue(&app, "docx");
    *d = Doc { base, path: None, name, dirty: false, leaving: false };
    title(&win, &d);
    Ok(Opened { doc: Some(v), text: None, kind: "docx".into(), name: d.name.clone(), saved: false, macros: false })
}

#[tauri::command(async)]
fn open_file(app: AppHandle, win: WebviewWindow, doc: Doc_, path: Option<PathBuf>) -> Result<Option<Opened>, String> {
    let path = match path { Some(p) => p, None => {
        let Some(f) = win.dialog().file().set_parent(&win).add_filter("Documents", &["docx", "docm", "dotx", "dotm", "txt", "md", "html", "htm"]).blocking_pick_file() else { return Ok(None) };
        f.into_path().map_err(|e| e.to_string())?
    } };
    let (kind, name) = (ext(&path), file_name(&path));
    let opened = if matches!(kind.as_str(), "txt" | "md" | "html" | "htm") {
        let b = std::fs::read(&path).map_err(|e| format!("Could not open {name}: {e}"))?;
        let base = engine::blank();
        let v = engine::read(&base)?;
        // Text is taken into a new document, so the original stays as it is until saved over.
        *doc.lock() = Doc { base, path: None, name: format!("{}.docx", stem(&name)), dirty: false, leaving: false };
        Opened { doc: Some(v), text: Some(text(&b)), kind, name, saved: false, macros: false }
    } else if kind == "doc" || kind == "rtf" || kind == "odt" {
        return Err(format!("Pagewell cannot open .{kind} files. Save it as .docx in the program that made it."));
    } else {
        let (base, v) = guard("opening the file", || { let b = Package::open(&path)?; let v = engine::read(&b)?; Ok((b, v)) })?;
        if let Some((_, name)) = fresh().filter(|f| f.0 == path) {
            // Kept as unsaved work at once, since the file it came in goes away.
            shell::keep_rescue(&app, "docx", &name, None, &base.to_bytes()?)?;
            let _ = std::fs::remove_file(&path);
            let mut d = doc.lock();
            *d = Doc { base, path: None, name: name.clone(), dirty: true, leaving: false };
            title(&win, &d);
            return Ok(Some(Opened { doc: Some(v), text: None, kind, name, saved: false, macros: false }));
        }
        let own = matches!(kind.as_str(), "docx" | "docm" | "dotm");
        let macros = engine::has_macros(&base);
        *doc.lock() = Doc { base, path: own.then(|| path.clone()), name: if own { name.clone() } else { format!("{}.docx", stem(&name)) }, dirty: false, leaving: false };
        Opened { doc: Some(v), text: None, kind, name, saved: own, macros }
    };
    shell::drop_rescue(&app, "docx");
    shell::remember(&app, &path);
    title(&win, &doc.lock());
    Ok(Some(opened))
}
/// Text in UTF-8 or UTF-16, otherwise read as the usual Western encoding.
fn text(b: &[u8]) -> String {
    match b {
        [0xff, 0xfe, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xfe, 0xff, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into(),
        _ => String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|c| *c as char).collect()),
    }
}

/// Continues with work left by a copy that stopped. The rescued file is kept until this copy has its own.
#[tauri::command(async)]
fn open_rescue(app: AppHandle, win: WebviewWindow, doc: Doc_, file: PathBuf) -> Result<Opened, String> {
    let r = shell::rescues(&app).into_iter().find(|r| r.file == file).ok_or("The unsaved work is no longer there.")?;
    let (base, v) = guard("opening the unsaved work", || { let b = Package::open(&r.file)?; let v = engine::read(&b)?; Ok((b, v)) })?;
    let bytes = base.to_bytes()?;
    shell::keep_rescue(&app, "docx", &r.name, r.path.as_deref(), &bytes)?;
    shell::forget_rescue(&r.file);
    let mut d = doc.lock();
    *d = Doc { base, path: r.path, name: r.name.clone(), dirty: true, leaving: false };
    title(&win, &d);
    Ok(Opened { doc: Some(v), text: None, kind: "docx".into(), name: r.name, saved: false, macros: false })
}
#[tauri::command(async)]
fn forget_rescue(app: AppHandle, file: PathBuf) { if shell::rescues(&app).iter().any(|r| r.file == file) { shell::forget_rescue(&file); } }

/// Runs engine work so that a bug in it ends as a message. A panic in a command would leave the window waiting without a word.
fn guard<T>(doing: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(format!("Pagewell ran into a problem while {doing}. Your document is still open here and the file on disk was not changed.")))
}
fn package(base: &Package, doc: &Value, kind: &str) -> Result<Vec<u8>, String> {
    let bytes = guard("saving", || { let mut p = engine::write(base, doc)?; engine::set_kind(&mut p, kind)?; p.to_bytes() })?;
    // Never replace a good file with one that cannot be read back.
    guard("checking the saved file", || Package::from_bytes(bytes.clone()).and_then(|p| engine::read(&p))).map_err(|e| format!("The document could not be saved, and the file on disk was left as it was. {e}"))?;
    Ok(bytes)
}

#[derive(Serialize)]
struct Saved { name: String,
    /// Nothing was saved yet: this place cannot hold the macros, so the user is asked first.
    ask: Option<PathBuf> }
#[tauri::command(async)]
fn save_file(app: AppHandle, win: WebviewWindow, state: Doc_, doc: Value, choose: bool, path: Option<PathBuf>, drop: bool) -> Result<Option<Saved>, String> {
    let (base, known, name) = { let d = state.lock(); (d.base.clone(), d.path.clone(), d.name.clone()) };
    let macros = engine::has_macros(&base);
    let path = match path.or(known.filter(|_| !choose)) { Some(p) => p, None => {
        let mut kinds = vec![("Word document", "docx")];
        if macros { kinds.push(("Word macro-enabled document", "docm")); kinds.push(("Word macro-enabled template", "dotm")); }
        // The kind the file has now comes first, which is the one the dialog offers.
        let now = kinds.iter().position(|k| name.to_lowercase().ends_with(k.1)).unwrap_or(0);
        kinds.swap(0, now);
        let mut ask = win.dialog().file().set_parent(&win).set_file_name(format!("{}.{}", stem(&name), kinds[0].1));
        for (label, e) in &kinds { ask = ask.add_filter(*label, &[*e]); }
        let Some(f) = ask.blocking_save_file() else { return Ok(None) };
        let p = f.into_path().map_err(|e| e.to_string())?;
        if kinds.iter().any(|k| k.1 == ext(&p)) { p } else { let mut s = p.into_os_string(); s.push("."); s.push(kinds[0].1); s.into() }
    } };
    let kind = ext(&path);
    let loses = macros && !matches!(kind.as_str(), "docm" | "dotm");
    if loses && !drop { return Ok(Some(Saved { name: file_name(&path), ask: Some(path) })); }
    let bytes = package(&base, &doc, &kind)?;
    ooxml::write_file(&path, &bytes)?;
    let mut d = state.lock();
    d.name = file_name(&path);
    d.path = Some(path.clone());
    d.dirty = false;
    if loses { engine::set_kind(&mut d.base, &kind)?; }
    shell::drop_rescue(&app, "docx");
    shell::remember(&app, &path);
    title(&win, &d);
    Ok(Some(Saved { name: d.name.clone(), ask: None }))
}
/// Renames the file, or names a document that has not been saved yet.
#[tauri::command(async)]
fn rename_file(app: AppHandle, win: WebviewWindow, state: Doc_, name: String) -> Result<String, String> {
    let mut d = state.lock();
    if let Some(p) = d.path.clone().filter(|p| p.exists()) { let to = shell::rename(&app, &p, &name)?; d.name = file_name(&to); d.path = Some(to); }
    else { d.name = shell::named(&name, if d.name.contains('.') { &d.name } else { "a.docx" })?; }
    title(&win, &d);
    Ok(d.name.clone())
}
/// Writes text the window made (.txt, .md or .html) without changing which file is open.
#[tauri::command(async)]
fn export_text(win: WebviewWindow, state: Doc_, text: String, kind: String, path: Option<PathBuf>) -> Result<Option<String>, String> {
    let label = match kind.as_str() { "md" => "Markdown", "html" => "Web page", "txt" => "Plain text", _ => return Err("Unknown format".into()) };
    let path = match path { Some(p) => p, None => {
        let name = format!("{}.{kind}", stem(&state.lock().name));
        let Some(f) = win.dialog().file().set_parent(&win).set_file_name(name).add_filter(label, &[&kind]).blocking_save_file() else { return Ok(None) };
        let p = f.into_path().map_err(|e| e.to_string())?;
        if p.extension().is_some() { p } else { p.with_extension(&kind) }
    } };
    ooxml::write_file(&path, text.as_bytes())?;
    Ok(Some(file_name(&path)))
}
#[tauri::command(async)]
fn rescue(app: AppHandle, state: Doc_, doc: Value) -> Result<(), String> {
    let (base, path, name) = { let d = state.lock(); (d.base.clone(), d.path.clone(), d.name.clone()) };
    let bytes = guard("keeping a copy of unsaved work", || engine::write(&base, &doc)?.to_bytes())?;
    let d = state.lock();
    if d.dirty { shell::keep_rescue(&app, "docx", &name, path.as_deref(), &bytes)?; }
    Ok(())
}
#[tauri::command(async)]
fn set_dirty(win: WebviewWindow, state: Doc_, dirty: bool) { let mut d = state.lock(); d.dirty = dirty; title(&win, &d); }

#[tauri::command(async)]
fn picture(state: Doc_, name: String) -> Option<String> {
    let d = state.lock();
    let b = d.base.parts.get(&name)?;
    Some(format!("data:{};base64,{}", engine::picture_type(b)?.0, B64.encode(b)))
}
#[tauri::command(async)]
fn add_picture(state: Doc_, data: String) -> Result<String, String> {
    let bytes = B64.decode(data.split_once("base64,").map_or(data.as_str(), |d| d.1)).map_err(|_| "This picture is damaged.")?;
    engine::add_picture(&mut state.lock().base, bytes)
}
#[tauri::command(async)]
fn open_link(url: String) -> Result<(), String> {
    let low = url.to_lowercase();
    if !["http://", "https://", "mailto:"].iter().any(|s| low.starts_with(s)) || url.chars().any(char::is_control) { return Err("Pagewell opens only web and e-mail links.".into()); }
    if std::env::var_os("OFFICE_TEST").is_some() { return Ok(()); }
    std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn().map(|_| ()).map_err(|e| format!("Could not open the link: {e}"))
}
/// Closes the window after the user has answered what to do with unsaved work.
#[tauri::command(async)]
fn clipboard() -> shell::clipboard::Held { shell::clipboard::held() }
#[tauri::command(async)]
fn leave(app: AppHandle, win: WebviewWindow, state: Doc_) { state.lock().leaving = true; shell::drop_rescue(&app, "docx"); let _ = win.destroy(); }

#[tauri::command(async)]
fn pick_pdf(win: WebviewWindow, name: String) -> Option<PathBuf> {
    win.dialog().file().set_parent(&win).set_file_name(shell::pdf::name(&name)).add_filter("PDF", &["pdf"]).blocking_save_file()?.into_path().ok().map(shell::pdf::ending)
}
#[tauri::command(async)]
fn make_pdf(win: WebviewWindow, path: PathBuf) -> Result<(), String> { shell::pdf::save(&win, &path) }

#[tauri::command(async)]
fn printers() -> shell::print::Printers { shell::print::printers() }
#[tauri::command(async)]
fn print_page(win: WebviewWindow, job: shell::print::Job) -> Result<(), String> { shell::print::print(&win, job) }

#[tauri::command(async)]
fn print_paper(win: WebviewWindow, on: bool) -> Result<(), String> { shell::print::paper(&win, on) }

fn main() {
    let base = engine::blank();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Shared(Mutex::new(Doc { base, path: None, name: "Document".into(), dirty: false, leaving: false })))
        .setup(|app| { let w = shell::window(app.handle(), "main", "docs/index.html", "Pagewell")?; if std::env::args().nth(2).as_deref() == Some("--beside") { half(&w, true)?; } Ok(()) })
        .invoke_handler(tauri::generate_handler![rename_file, shell::look::appearance, shell::update::check_update, shell::update::install_update, shell::spell::spell_languages, shell::spell::spell_check, shell::spell::spell_suggest, shell::spell::spell_learn, pick_pdf, make_pdf, printers, print_page, print_paper, clipboard, open_window, start, recent, new_doc, open_file, open_rescue, forget_rescue, save_file, export_text, rescue, set_dirty, pick_file, other_file, open_made, recipients, picture, add_picture, open_link, leave])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let d = window.state::<Shared>();
                let d = d.lock();
                if d.dirty && !d.leaving { api.prevent_close(); let _ = window.emit("ask-close", ()); }
            }
        })
        .run(tauri::generate_context!())
        .expect("Pagewell could not start");
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_panic_becomes_a_message() {
        assert!(super::guard::<()>("saving", || panic!("test")).unwrap_err().contains("while saving"));
    }
}
