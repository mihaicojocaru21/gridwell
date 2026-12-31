//! Light or dark, or the same as Windows. Each app keeps its own choice.
use crate::data;
use tauri::{window::Color, AppHandle, Manager, Theme, WebviewWindow};

pub(crate) fn look(app: &AppHandle) -> String { data(app, "look.txt").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default() }
/// Nothing means the same as Windows.
pub(crate) fn theme_named(name: &str) -> Option<Theme> { match name { "light" => Some(Theme::Light), "dark" => Some(Theme::Dark), _ => None } }
/// What was chosen: "light", "dark" or "" for the same as Windows. With `to`, that is chosen from now on.
#[tauri::command(async)]
pub fn appearance(app: AppHandle, to: Option<String>) -> Result<String, String> {
    let Some(to) = to else { return Ok(look(&app)) };
    for w in app.webview_windows().values() { w.set_theme(theme_named(&to)).map_err(|e| e.to_string())?; paint(w); }
    if let Some(f) = data(&app, "look.txt") { std::fs::write(f, &to).map_err(|e| format!("The choice could not be kept: {e}"))?; }
    Ok(to)
}
/// The colour before the page is there, and at the edge while the window grows: `--mica` in ui/kit/kit.css.
pub fn paint(w: &WebviewWindow) { let _ = w.set_background_color(Some(if matches!(w.theme(), Ok(Theme::Dark)) { Color(0x20, 0x22, 0x22, 255) } else { Color(0xf1, 0xf3, 0xf3, 255) })); }
