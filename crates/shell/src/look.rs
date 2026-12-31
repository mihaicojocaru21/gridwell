//! Light or dark, or the same as Windows. Each app keeps its own choice.
use crate::data;
use tauri::{AppHandle, Manager, Theme};

pub(crate) fn look(app: &AppHandle) -> String { data(app, "look.txt").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default() }
/// Nothing means the same as Windows.
pub(crate) fn theme_named(name: &str) -> Option<Theme> { match name { "light" => Some(Theme::Light), "dark" => Some(Theme::Dark), _ => None } }
/// What was chosen: "light", "dark" or "" for the same as Windows. With `to`, that is chosen from now on.
#[tauri::command(async)]
pub fn appearance(app: AppHandle, to: Option<String>) -> Result<String, String> {
    let Some(to) = to else { return Ok(look(&app)) };
    for w in app.webview_windows().values() { w.set_theme(theme_named(&to)).map_err(|e| e.to_string())?; }
    if let Some(f) = data(&app, "look.txt") { std::fs::write(f, &to).map_err(|e| format!("The choice could not be kept: {e}"))?; }
    Ok(to)
}
