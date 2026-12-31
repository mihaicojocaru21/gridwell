//! The window of the setup, drawn with the apps' own kit (ui/setup). Windows' plain message box is only used
//! where that cannot be shown.
use crate::{APPS, Outcome, Step, install, remove, system::Places};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use tauri::{AppHandle, State, WebviewUrl, WebviewWindowBuilder, WindowEvent, utils::config::WindowEffectsConfig, window::{Color, Effect}};
use windows::{Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONERROR, MB_ICONQUESTION, MB_OK, MB_YESNO, MessageBoxW}, core::HSTRING};

struct Work { places: Places, packed: Option<Vec<u8>>, busy: AtomicBool }
#[derive(Serialize)]
struct Start { mode: &'static str, folder: String, apps: Vec<(&'static str, &'static str)> }

#[tauri::command]
fn begin(w: State<Work>) -> Start {
    let mode = if w.packed.is_none() { "remove" } else if w.places.installed() { "update" } else { "install" };
    Start { mode, folder: w.places.apps.display().to_string(), apps: APPS.iter().map(|a| (a.name, a.about)).collect() }
}
/// Installs or removes. `tick` is the box in the window: desktop shortcuts, or deleting the settings too.
#[tauri::command(async)]
fn go(w: State<Work>, tick: bool) -> Outcome<Step> {
    if w.busy.swap(true, SeqCst) { return Err("The setup is already at work".into()); }
    let r = match &w.packed { Some(p) => install(&w.places, p, tick), None => remove(&w.places, tick) };
    w.busy.store(false, SeqCst);
    r
}
#[tauri::command]
fn open_app(w: State<Work>, index: usize) -> Outcome<()> {
    let a = APPS.get(index).ok_or("There is no such app")?;
    std::process::Command::new(w.places.exe(a)).spawn().map(|_| ()).map_err(crate::say("The app could not be opened"))
}
#[tauri::command]
fn leave(app: AppHandle) { app.exit(0); }

pub fn window(places: Places, packed: Option<Vec<u8>>) -> Outcome<()> {
    let test = std::env::var_os("OFFICE_TEST").is_some();
    tauri::Builder::default()
        .manage(Work { places, packed, busy: AtomicBool::new(false) })
        .setup(move |app| {
            let mica = !test && windows_version::OsVersion::current().build >= 22000;
            let page = WebviewUrl::App(if mica { "setup/index.html?mica&bar=fixed" } else { "setup/index.html?bar=fixed" }.into());
            // The web view's own files go to the temporary folder, so the setup leaves nothing among the user's settings.
            let mut b = WebviewWindowBuilder::new(app, "main", page).title("Gridwell, Pagewell and Slidewell").inner_size(520.0, 516.0).resizable(false).maximizable(false).center().focused(!test).decorations(false)
                .data_directory(std::env::temp_dir().join("gridwell-setup"));
            if mica { b = b.transparent(true).effects(WindowEffectsConfig { effects: vec![Effect::Mica], ..Default::default() }); } else { b = b.background_color(Color(243, 243, 243, 255)); }
            b.build()?; Ok(())
        })
        .invoke_handler(tauri::generate_handler![begin, go, open_app, leave])
        // A half-finished copy would be worse than waiting a second.
        .on_window_event(|w, e| if let WindowEvent::CloseRequested { api, .. } = e { if tauri::Manager::state::<Work>(w).busy.load(SeqCst) { api.prevent_close(); } })
        .run(tauri::generate_context!()).map_err(crate::say("The setup window could not be opened"))
}

const TITLE: &str = "Gridwell, Pagewell and Slidewell";
pub fn problem(e: &str) { unsafe { MessageBoxW(None, &HSTRING::from(e), &HSTRING::from(TITLE), MB_OK | MB_ICONERROR); } }
pub fn ask(q: &str) -> bool { unsafe { MessageBoxW(None, &HSTRING::from(q), &HSTRING::from(TITLE), MB_YESNO | MB_ICONQUESTION) == IDYES } }
