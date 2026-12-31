//! What the three apps share outside their documents: the window, recent files and unsaved work.
pub mod clipboard;
pub mod look;
pub mod pdf;
pub mod print;
pub mod spell;
pub mod update;
use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use tauri::{utils::config::WindowEffectsConfig, window::{Color, Effect}, AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Opens a window on a page under ui/, with Mica behind it where Windows has it.
/// With OFFICE_TEST set, it opens without taking the keyboard from whatever the user is doing.
pub fn window(app: &AppHandle, label: &str, page: &str, title: &str) -> tauri::Result<WebviewWindow> {
    let test = std::env::var_os("OFFICE_TEST").is_some();
    // Screenshots taken by tests cannot see through a transparent window.
    let mica = !test && windows_version::OsVersion::current().build >= 22000;
    // The main window draws its own bar, in the colours of the app. `winbar` in ui/kit/kit.js has the buttons.
    let bar = label == "main";
    let url = WebviewUrl::App(format!("{page}?{}{}", if mica { "mica&" } else { "" }, if bar { "bar" } else { "" }).into());
    let mut b = WebviewWindowBuilder::new(app, label, url).title(title).inner_size(1280.0, 820.0).min_inner_size(760.0, 480.0)
        .focused(!test).disable_drag_drop_handler().decorations(!bar).theme(look::theme_named(&look::look(app)));
    if mica {
        b = b.transparent(true).effects(WindowEffectsConfig { effects: vec![Effect::Mica], ..Default::default() });
    } else { b = b.background_color(Color(243, 243, 243, 255)); }
    b.build()
}

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
/// Test copies keep their files apart, so they can never touch the user's unsaved work.
fn folder(app: &AppHandle) -> Option<PathBuf> { let d = app.path().app_local_data_dir().ok()?; Some(if std::env::var_os("OFFICE_TEST").is_some() { d.join("test") } else { d }) }
pub fn data(app: &AppHandle, name: &str) -> Option<PathBuf> { let d = folder(app)?; std::fs::create_dir_all(&d).ok()?; Some(d.join(name)) }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Recent { pub path: PathBuf, pub name: String, pub folder: String, pub time: u64 }

/// Files opened or saved lately, newest first. Files that no longer exist are left out.
pub fn recent(app: &AppHandle) -> Vec<Recent> {
    let list: Vec<Recent> = data(app, "recent.json").and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    list.into_iter().filter(|r| r.path.exists()).collect()
}
pub fn remember(app: &AppHandle, path: &Path) {
    if std::env::var_os("OFFICE_TEST").is_some() { return; }
    let text = |s: Option<&std::ffi::OsStr>| s.map_or(String::new(), |s| s.to_string_lossy().into());
    let mut list = recent(app);
    list.retain(|r| r.path != path);
    list.insert(0, Recent { path: path.into(), name: text(path.file_name()), folder: text(path.parent().map(Path::as_os_str)), time: now() });
    list.truncate(30);
    if let (Some(p), Ok(b)) = (data(app, "recent.json"), serde_json::to_vec(&list)) { let _ = std::fs::write(p, b); }
}

/// A file name made from what the user typed: the kind of file stays as it is.
pub fn named(stem: &str, old: &str) -> Result<String, String> {
    let stem = stem.trim().trim_end_matches('.');
    if stem.is_empty() { return Err("Type a name for the file".into()); }
    if stem.chars().any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c)) { return Err(r#"A file name cannot have any of these: \ / : * ? " < > |"#.into()); }
    Ok(Path::new(old).extension().map_or(stem.into(), |e| format!("{stem}.{}", e.to_string_lossy())))
}
/// Renames a file in its folder. Never replaces another file.
pub fn rename(app: &AppHandle, path: &Path, stem: &str) -> Result<PathBuf, String> {
    let name = named(stem, &path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()))?;
    let to = path.with_file_name(&name);
    let same = to.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
    if !same && to.exists() { return Err(format!("There is already a file called {name} in this folder")); }
    std::fs::rename(path, &to).map_err(|e| format!("The file could not be renamed: {e}"))?;
    remember(app, &to);
    Ok(to)
}

/// Unsaved work, kept so that it can be offered again after a crash or a power cut.
#[derive(Serialize, Deserialize)]
pub struct Rescue { pub name: String, pub path: Option<PathBuf>, pub time: u64, pub file: PathBuf }
fn rescue_name(ext: &str) -> String { format!("unsaved-{}.{ext}", std::process::id()) }
/// Call every so often with the document's bytes while there are unsaved changes.
pub fn keep_rescue(app: &AppHandle, ext: &str, name: &str, path: Option<&Path>, bytes: &[u8]) -> Result<(), String> {
    let file = data(app, &rescue_name(ext)).ok_or("There is no place to keep unsaved work.")?;
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    let r = Rescue { name: name.into(), path: path.map(Into::into), time: now(), file: file.clone() };
    std::fs::write(file.with_extension("json"), serde_json::to_vec(&r).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
/// Call after saving, and when the user chooses to discard.
pub fn drop_rescue(app: &AppHandle, ext: &str) { if let Some(f) = data(app, &rescue_name(ext)) { forget_rescue(&f); } }
pub fn forget_rescue(file: &Path) { let _ = std::fs::remove_file(file); let _ = std::fs::remove_file(file.with_extension("json")); }
/// Work left behind by copies of the app that are no longer running.
pub fn rescues(app: &AppHandle) -> Vec<Rescue> {
    let Some(dir) = folder(app) else { return vec![] };
    let mine = std::process::id().to_string();
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json") && p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.strip_prefix("unsaved-")).is_some_and(|pid| pid != mine && !running(pid)))
        .filter_map(|p| serde_json::from_slice::<Rescue>(&std::fs::read(p).ok()?).ok()).filter(|r| r.file.exists()).collect()
}
fn running(pid: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let me = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase())).unwrap_or_default();
    std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]).creation_flags(0x0800_0000).output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&me))
}

/// The file the app was asked to open, when started by double-clicking one.
pub fn file_argument() -> Option<PathBuf> { std::env::args_os().nth(1).map(PathBuf::from).filter(|p| p.is_file()) }

#[cfg(test)]
mod name_tests {
    use super::named;
    #[test]
    fn names_keep_their_kind() {
        assert_eq!(named(" Budget 2027. ", "old.xlsx").unwrap(), "Budget 2027.xlsx");
        assert_eq!(named("v1.2 notes", "a.b.docx").unwrap(), "v1.2 notes.docx");
        assert_eq!(named("Plan", "Untitled").unwrap(), "Plan");
        for bad in ["", "  ", "..", "a/b", r"..\a", "a:b", "what?"] { assert!(named(bad, "x.docx").is_err(), "{bad}"); }
    }
}
