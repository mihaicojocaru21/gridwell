#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The desktop shell: files, pictures and the second window of the slide show. The deck itself is edited in the window.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use slidewell_engine::{self as engine, Deck, Package};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::{ipc::Response, AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

/// `base` is the package the deck was read from, plus pictures added since.
struct Doc { base: Package, path: Option<PathBuf>, name: String, dirty: bool }
impl Doc { fn new() -> Doc { Doc { base: engine::blank(), path: None, name: "Untitled".into(), dirty: false } } }
struct Shared(Mutex<Doc>);
impl Shared { fn lock(&self) -> MutexGuard<'_, Doc> { self.0.lock().unwrap_or_else(|e| e.into_inner()) } }
type D<'a> = State<'a, Shared>;

fn testing() -> bool { std::env::var_os("OFFICE_TEST").is_some() }
fn title(win: &WebviewWindow, d: &Doc) { let _ = win.set_title(&format!("{}{} - Slidewell", if d.dirty { "*" } else { "" }, d.name)); }
fn file_name(p: &Path) -> String { p.file_name().map_or("Untitled".into(), |n| n.to_string_lossy().into_owned()) }
fn err(e: impl std::fmt::Display) -> String { e.to_string() }

#[derive(Serialize)]
struct Opened { deck: Deck, name: String, path: Option<PathBuf> }
#[derive(Serialize)]
struct Start { opened: Option<Opened>, error: Option<String>, recent: Vec<shell::Recent>, rescues: Vec<shell::Rescue>, test: bool }

fn load(win: &WebviewWindow, doc: &Shared, path: &Path) -> Result<Opened, String> {
    let base = Package::open(path)?;
    let deck = engine::open(&base)?;
    let mut d = doc.lock();
    *d = Doc { base, path: Some(path.into()), name: file_name(path), dirty: false };
    title(win, &d);
    shell::remember(win.app_handle(), path);
    Ok(Opened { deck, name: d.name.clone(), path: d.path.clone() })
}
#[tauri::command(async)]
fn start(win: WebviewWindow, doc: D) -> Start {
    let app = win.app_handle();
    let (mut opened, mut error) = (None, None);
    if let Some(p) = shell::file_argument() { match load(&win, &doc, &p) { Ok(o) => opened = Some(o), Err(e) => error = Some(format!("{} could not be opened. {e}", file_name(&p))) } }
    Start { opened, error, recent: shell::recent(app), rescues: if testing() { vec![] } else { shell::rescues(app) }, test: testing() }
}
#[tauri::command(async)]
fn recent(app: AppHandle) -> Vec<shell::Recent> { shell::recent(&app) }

#[tauri::command(async)]
fn open_file(win: WebviewWindow, doc: D, path: Option<PathBuf>) -> Result<Option<Opened>, String> {
    let path = match path {
        Some(p) => p,
        None => { let Some(f) = win.dialog().file().set_parent(&win).add_filter("Presentations", &["pptx", "potx", "ppsx"]).blocking_pick_file() else { return Ok(None) }; f.into_path().map_err(err)? }
    };
    load(&win, &doc, &path).map(Some)
}
#[tauri::command(async)]
fn new_file(win: WebviewWindow, doc: D) { let mut d = doc.lock(); *d = Doc::new(); title(&win, &d); }
#[tauri::command(async)]
fn set_dirty(win: WebviewWindow, doc: D, dirty: bool) { let mut d = doc.lock(); d.dirty = dirty; title(&win, &d); }

#[derive(Serialize)]
struct Saved { name: String, path: PathBuf }
#[tauri::command(async)]
fn save_file(win: WebviewWindow, doc: D, deck: String, choose: bool, path: Option<PathBuf>) -> Result<Option<Saved>, String> {
    // The document is not locked while a dialog is open.
    let (known, name) = { let d = doc.lock(); (d.path.clone().filter(|p| !choose && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pptx"))), d.name.clone()) };
    let path = match path.or(known) {
        Some(p) => p,
        None => {
            let stem = name.rsplit_once('.').map_or(name.as_str(), |n| n.0);
            let Some(f) = win.dialog().file().set_parent(&win).set_file_name(format!("{stem}.pptx")).add_filter("PowerPoint presentation", &["pptx"]).blocking_save_file() else { return Ok(None) };
            let p = f.into_path().map_err(err)?;
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pptx")) { p } else { let mut s = p.into_os_string(); s.push(".pptx"); s.into() }
        }
    };
    let deck: Deck = serde_json::from_str(&deck).map_err(|e| format!("The presentation could not be saved: {e}"))?;
    let mut d = doc.lock();
    let mut out = engine::write(&d.base, &deck)?;
    // A template or slide show opened and saved as .pptx is an ordinary presentation from then on.
    if let Some(t) = out.parts.get_mut("[Content_Types].xml") { let s = String::from_utf8_lossy(t).replace("presentationml.template.main+xml", "presentationml.presentation.main+xml").replace("presentationml.slideshow.main+xml", "presentationml.presentation.main+xml"); *t = s.into_bytes(); }
    out.save(&path)?;
    (d.name, d.path) = (file_name(&path), Some(path.clone()));
    let name = d.name.clone();
    title(&win, &d);
    drop(d);
    shell::remember(win.app_handle(), &path);
    shell::drop_rescue(win.app_handle(), "pptx");
    Ok(Some(Saved { name, path }))
}
/// Renames the file, or names a presentation that has not been saved yet.
#[tauri::command(async)]
fn rename_file(app: AppHandle, win: WebviewWindow, doc: D, name: String) -> Result<Saved, String> {
    let mut d = doc.lock();
    if let Some(p) = d.path.clone().filter(|p| p.exists()) { let to = shell::rename(&app, &p, &name)?; d.name = file_name(&to); d.path = Some(to); }
    else { d.name = shell::named(&name, "a.pptx")?; }
    title(&win, &d);
    Ok(Saved { name: d.name.clone(), path: d.path.clone().unwrap_or_default() })
}
#[tauri::command(async)]
fn rescue(app: AppHandle, doc: D, deck: String) -> Result<(), String> {
    let deck: Deck = serde_json::from_str(&deck).map_err(err)?;
    let (base, name, path) = { let d = doc.lock(); (d.base.clone(), d.name.clone(), d.path.clone()) };
    shell::keep_rescue(&app, "pptx", &name, path.as_deref(), &engine::write(&base, &deck)?.to_bytes()?)
}
#[tauri::command(async)]
fn forget_rescue(app: AppHandle, file: Option<PathBuf>) {
    match file { Some(f) if shell::rescues(&app).iter().any(|r| r.file == f) => shell::forget_rescue(&f), Some(_) => {}, None => shell::drop_rescue(&app, "pptx") }
}
#[tauri::command(async)]
fn restore(win: WebviewWindow, doc: D, file: PathBuf) -> Result<Opened, String> {
    let r = shell::rescues(win.app_handle()).into_iter().find(|r| r.file == file).ok_or("The unsaved copy is no longer there.")?;
    let base = Package::open(&r.file)?;
    let deck = engine::open(&base)?;
    let mut d = doc.lock();
    *d = Doc { base, path: r.path, name: r.name, dirty: true };
    title(&win, &d);
    Ok(Opened { deck, name: d.name.clone(), path: d.path.clone() })
}

/// The bytes of a picture, sound or film in the presentation.
#[tauri::command(async)]
fn media(doc: D, part: String) -> Result<Response, String> { doc.lock().base.parts.get(&part).map(|b| Response::new(b.clone())).ok_or_else(|| "This picture is missing from the file.".into()) }
#[tauri::command(async)]
fn add_media(doc: D, ext: String, data: String) -> Result<String, String> { engine::add_media(&mut doc.lock().base, &ext, STANDARD.decode(data).map_err(err)?) }
#[tauri::command(async)]
fn pick_media(win: WebviewWindow, doc: D, video: bool) -> Result<Vec<(String, String)>, String> {
    let (label, ext): (_, &[&str]) = if video { ("Video and audio", &["mp4", "m4v", "webm", "mp3", "wav", "m4a"]) } else { ("Pictures", &["png", "jpg", "jpeg", "gif", "svg", "bmp", "webp"]) };
    let Some(files) = win.dialog().file().set_parent(&win).add_filter(label, ext).blocking_pick_files() else { return Ok(vec![]) };
    files.into_iter().map(|f| { let p = f.into_path().map_err(err)?; let data = std::fs::read(&p).map_err(|e| format!("{} could not be read: {e}", file_name(&p)))?; let ext = p.extension().map_or(String::new(), |e| e.to_string_lossy().into_owned()); Ok((engine::add_media(&mut doc.lock().base, &ext, data)?, file_name(&p))) }).collect()
}
/// Keeps what was copied where another Slidewell window can fetch it, with its pictures and charts.
#[tauri::command(async)]
fn stash(app: AppHandle, doc: D, data: String, text: String) -> Result<(), String> {
    let mut p = engine::carry::pack(&doc.lock().base, &data);
    p.parts.insert("data.json".into(), data.into_bytes());
    p.parts.insert("text.txt".into(), text.into_bytes());
    p.save(&shell::data(&app, STASH).ok_or("There is no place to keep the copy.")?)
}
const STASH: &str = "copied.zip";
/// Fetches it, if it is the copy with this mark or, without a mark, this text. Its parts join this presentation.
#[tauri::command(async)]
fn unstash(app: AppHandle, doc: D, mark: Option<String>, text: String) -> Option<String> {
    let mut p = Package::open(&shell::data(&app, STASH)?).ok()?;
    let mut take = |n: &str| p.parts.remove(n).and_then(|b| String::from_utf8(b).ok());
    let (data, was) = (take("data.json")?, take("text.txt")?);
    let plain = |s: &str| s.replace("\r\n", "\n").trim().to_string();
    if match mark { Some(m) => !data.contains(&format!("\"page\":\"{m}\"")), None => plain(&was) != plain(&text) } { return None; }
    Some(engine::carry::unpack(&mut doc.lock().base, &p, &data))
}
#[tauri::command(async)]
fn clipboard() -> shell::clipboard::Held { shell::clipboard::held() }

/// Saves pictures of slides: one to a chosen file, several into a chosen folder.
#[tauri::command(async)]
fn export_images(win: WebviewWindow, images: Vec<String>, stem: String, folder: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    let data = images.iter().map(|i| STANDARD.decode(i).map_err(err)).collect::<Result<Vec<_>, _>>()?;
    let stem: String = stem.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect();
    if let ([one], None) = (data.as_slice(), &folder) {
        let Some(f) = win.dialog().file().set_parent(&win).set_file_name(format!("{stem}.png")).add_filter("PNG picture", &["png"]).blocking_save_file() else { return Ok(None) };
        let p = f.into_path().map_err(err)?;
        std::fs::write(&p, one).map_err(|e| format!("The picture could not be saved: {e}"))?;
        return Ok(Some(p));
    }
    let dir = match folder { Some(f) => f, None => { let Some(f) = win.dialog().file().set_parent(&win).blocking_pick_folder() else { return Ok(None) }; f.into_path().map_err(err)? } };
    // A new folder, so pictures already there are never replaced.
    let out = (1..).map(|i| dir.join(if i == 1 { format!("{stem} slides") } else { format!("{stem} slides {i}") })).find(|p| !p.exists()).unwrap_or(dir);
    std::fs::create_dir_all(&out).map_err(|e| format!("The folder could not be made: {e}"))?;
    for (i, d) in data.iter().enumerate() { std::fs::write(out.join(format!("Slide {:02}.png", i + 1)), d).map_err(|e| format!("The pictures could not be saved: {e}"))?; }
    Ok(Some(out))
}
#[tauri::command(async)]
fn open_link(url: String) -> Result<(), String> {
    let low = url.to_ascii_lowercase();
    if !["http://", "https://", "mailto:"].iter().any(|p| low.starts_with(p)) { return Err("Slidewell only opens web and email links.".into()); }
    if testing() { return Ok(()); }
    std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn().map(|_| ()).map_err(|e| format!("The link could not be opened: {e}"))
}

/// Full screen for the show. In tests the window stays as it is.
#[tauri::command(async)]
fn full_screen(win: WebviewWindow, on: bool) -> Result<(), String> { if testing() && std::env::var("OFFICE_TEST").as_deref() != Ok("full") { return Ok(()); } win.set_fullscreen(on).map_err(err) }
/// Opens the second window. With two screens it becomes the show, on the other screen; with one it holds the presenter's view.
#[tauri::command(async)]
fn second_window(win: WebviewWindow) -> Result<String, String> {
    let app = win.app_handle();
    if let Some(w) = app.get_webview_window("second") { let _ = w.destroy(); }
    let here = win.current_monitor().map_err(err)?;
    let other = win.available_monitors().map_err(err)?.into_iter().find(|m| Some(m.position()) != here.as_ref().map(|h| h.position())).filter(|_| !testing());
    let role = if other.is_some() { "show" } else { "presenter" };
    let w = shell::window(app, "second", &format!("slides/{role}.html"), if role == "show" { "Slidewell slide show" } else { "Presenter view - Slidewell" }).map_err(err)?;
    if let Some(m) = other { w.set_position(*m.position()).map_err(err)?; w.set_fullscreen(true).map_err(err)?; }
    Ok(role.into())
}
#[tauri::command(async)]
fn close_second(app: AppHandle) { if let Some(w) = app.get_webview_window("second") { let _ = w.destroy(); } }
/// The window asks first when there is unsaved work, then calls this.
#[tauri::command(async)]
fn close_now(app: AppHandle) { shell::drop_rescue(&app, "pptx"); for w in app.webview_windows().values() { let _ = w.destroy(); } }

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
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Shared(Mutex::new(Doc::new())))
        .setup(|app| {
            // Yesterday's copy is of no use to anyone.
            if let Some(f) = shell::data(app.handle(), STASH) { if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 86400)) { let _ = std::fs::remove_file(f); } }
            shell::window(app.handle(), "main", "slides/index.html", "Slidewell")?; Ok(()) })
        .invoke_handler(tauri::generate_handler![rename_file, shell::look::appearance, shell::update::check_update, shell::update::install_update, shell::spell::spell_languages, shell::spell::spell_check, shell::spell::spell_suggest, shell::spell::spell_learn, pick_pdf, make_pdf, printers, print_page, print_paper, clipboard, stash, unstash, start, recent, open_file, new_file, set_dirty, save_file, rescue, forget_rescue, restore, media, add_media, pick_media, export_images, open_link, full_screen, second_window, close_second, close_now])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                let app = window.app_handle();
                if app.state::<Shared>().lock().dirty { api.prevent_close(); let _ = window.emit("closing", ()); }
                else if let Some(w) = app.get_webview_window("second") { let _ = w.destroy(); }
            }
            WindowEvent::Destroyed if window.label() == "second" => { let _ = window.app_handle().emit_to("main", "second-closed", ()); }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("Slidewell could not start");
}
