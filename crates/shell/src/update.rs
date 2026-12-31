//! Looks for a newer version among the project's releases on GitHub, only when the user asks for it.
//! The request carries no more than any web request: nothing about the user or their files.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{os::windows::process::CommandExt, path::Path, process::Command};
use tauri::WebviewWindow;

const REPO: &str = "mihaicojocaru21/gridwell";
const SETUP: &str = "Gridwell-Setup.exe";
const NOW: &str = env!("CARGO_PKG_VERSION");

#[derive(Deserialize)]
struct Release { tag_name: String, #[serde(default)] body: Option<String>, assets: Vec<Asset> }
#[derive(Deserialize)]
struct Asset { name: String, browser_download_url: String, digest: Option<String> }
#[derive(Serialize)]
pub struct Update { now: &'static str, version: String, newer: bool, notes: String }

type Version = [u32; 3];
fn version(s: &str) -> Option<Version> {
    let mut parts = s.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}
fn spelled(v: Version) -> String { format!("{}.{}.{}", v[0], v[1], v[2]) }

/// Where releases are looked up. A test build can point this at a file of its own.
fn source() -> (String, String) {
    #[cfg(debug_assertions)]
    if let Ok(base) = std::env::var("OFFICE_UPDATES") { return (format!("{base}/latest.json"), base); }
    (format!("https://api.github.com/repos/{REPO}/releases/latest"), format!("https://github.com/{REPO}/releases/download/"))
}

/// Windows' own curl, so the apps need no network code.
fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let protocols = if cfg!(debug_assertions) { "=https,file" } else { "=https" };
    let out = Command::new(Path::new(&root).join(r"System32\curl.exe")).args(["-sSL", "--proto", protocols, "--connect-timeout", "10"]).args(args)
        .creation_flags(0x0800_0000).output().map_err(|e| format!("The update check could not start: {e}"))?;
    if out.status.success() { Ok(out.stdout) } else { Err("GitHub could not be reached. Check your internet connection and try again".into()) }
}
fn latest() -> Result<(Release, Version), String> {
    let all = curl(&["--max-time", "20", "-H", "Accept: application/vnd.github+json", "-w", "\n%{http_code}", &source().0])?;
    let text = String::from_utf8_lossy(&all);
    let (body, code) = text.rsplit_once('\n').unwrap_or((&text, ""));
    match code { "200" | "000" => {}, "404" => return Err("No version has been published yet".into()), "403" | "429" => return Err("GitHub is busy. Try again in an hour".into()), c => return Err(format!("GitHub answered with error {c}. Try again later")) }
    let r: Release = serde_json::from_str(body).map_err(|_| "The answer from GitHub could not be read")?;
    let v = version(&r.tag_name).ok_or("The newest version has a number that could not be read")?;
    Ok((r, v))
}
fn newer(v: Version) -> bool { version(NOW).is_some_and(|n| v > n) }

#[tauri::command(async)]
pub fn check_update() -> Result<Update, String> {
    let (r, v) = latest()?;
    Ok(Update { now: NOW, version: spelled(v), newer: newer(v), notes: r.body.unwrap_or_default() })
}
/// Downloads the setup, checks it against the checksum GitHub gives, starts it and closes this window, which asks about unsaved work first.
#[tauri::command(async)]
pub fn install_update(win: WebviewWindow) -> Result<(), String> {
    let (r, v) = latest()?;
    if !newer(v) { return Err("This is already the newest version".into()); }
    let a = r.assets.iter().find(|a| a.name == SETUP).ok_or("The new version has no setup file yet. Try again later")?;
    if !a.browser_download_url.starts_with(&source().1) { return Err("The new version points to an unexpected address, so it was not downloaded".into()); }
    let sum = a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).ok_or("The download has no checksum, so it was not installed")?;
    let file = std::env::temp_dir().join(format!("Gridwell-Setup-{}.exe", spelled(v)));
    curl(&["-f", "--max-time", "900", "-o", &file.to_string_lossy(), &a.browser_download_url])?;
    let bytes = std::fs::read(&file).map_err(|e| format!("The download could not be read: {e}"))?;
    if !matches(&bytes, sum) { let _ = std::fs::remove_file(&file); return Err("The download was damaged and has been deleted. Try again".into()); }
    Command::new(&file).spawn().map_err(|e| format!("The setup could not start: {e}"))?;
    win.close().map_err(|e| e.to_string())
}
fn matches(bytes: &[u8], sum: &str) -> bool { Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>().eq_ignore_ascii_case(sum) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_compare_by_number() {
        assert!(version("v0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("v1.2"), None);
        assert_eq!(version("1.2.3-beta"), None);
        assert_eq!(version("1.2.3.4"), None);
        assert!(version(NOW).is_some() && !newer(version(NOW).unwrap()));
    }
    #[test]
    fn a_changed_download_is_noticed() {
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(matches(b"abc", sum) && !matches(b"abd", sum));
    }
}
