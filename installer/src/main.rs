//! Setup and uninstaller in one. The setup carries the three apps at its end; the copy without them,
//! which it leaves next to the installed apps, is the uninstaller. Everything goes to the current user,
//! so no administrator is asked for.
//!
//! `installer --pack Setup.exe folder` makes the setup from the apps in a folder.
//! `/S` works without windows, `/desktop` adds desktop shortcuts, `/data` removes settings when uninstalling.
//! `/root folder` puts everything, registry included, under a test folder and a test key.
#![windows_subsystem = "windows"]

mod system;
mod ui;

use serde::Serialize;
use std::{fs, io::{self, Read, Write}, path::{Path, PathBuf}, process::ExitCode};
use system::Places;

pub struct App { name: &'static str, kind: &'static str, about: &'static str, types: &'static [&'static str], data: &'static str }
pub const APPS: [App; 3] = [
    App { name: "Gridwell", kind: "Excel workbook", about: "Spreadsheets", types: &["xlsx", "xlsm", "csv", "tsv"], data: "app.gridwell.desktop" },
    App { name: "Pagewell", kind: "Word document", about: "Documents", types: &["docx", "docm", "dotx"], data: "app.gridwell.pagewell" },
    App { name: "Slidewell", kind: "PowerPoint presentation", about: "Presentations", types: &["pptx", "potx", "ppsx"], data: "app.gridwell.slidewell" },
];
const MARK: &[u8; 16] = b"GRIDWELL-SETUP-1";
const UNINSTALLER: &str = "Uninstall.exe";

type Files = Vec<(String, Vec<u8>)>;
pub type Outcome<T> = Result<T, String>;
pub fn say<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ { move |e| format!("{what}: {e}") }

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|x| x.eq_ignore_ascii_case(a));
    if args.first().is_some_and(|a| a == "--pack") { return end(pack(Path::new(&args[1]), Path::new(&args[2])), true); }
    let quiet = has("/S");
    end(run(args.iter().position(|a| a == "/root").and_then(|i| args.get(i + 1)).map(PathBuf::from), quiet, has("/desktop"), has("/data")), quiet)
}
fn run(test: Option<PathBuf>, quiet: bool, desktop: bool, data: bool) -> Outcome<()> {
    let (places, packed) = (Places::find(test)?, split_self()?.1);
    if packed.is_none() { check_place(&places)?; }
    if quiet {
        let s = match &packed { Some(p) => install(&places, p, desktop), None => remove(&places, data) }?;
        return if s.open.is_empty() { Ok(()) } else { Err(format!("Close {} first", s.open.join(" and "))) };
    }
    if system::has_webview() { return ui::window(places, packed); }
    if packed.is_some() { return Err("The apps need Microsoft Edge WebView2, which is missing on this computer. Install it from Microsoft’s website, then start this setup again".into()); }
    if !ui::ask("Remove the three apps? Your files and settings stay where they are.") { return Ok(()); }
    let s = remove(&places, false)?;
    if s.open.is_empty() { Ok(()) } else { Err(format!("Close {} first, then try again", s.open.join(" and "))) }
}
fn end(r: Outcome<()>, quiet: bool) -> ExitCode {
    let Err(e) = r else { return ExitCode::SUCCESS };
    if quiet { eprintln!("{e}"); } else { ui::problem(&e); }
    ExitCode::FAILURE
}

// ---- The file itself: program, then packed apps, their length, the mark ----
fn split_self() -> Outcome<(Vec<u8>, Option<Vec<u8>>)> {
    let mut all = std::env::current_exe().and_then(fs::read).map_err(say("Setup could not read its own file"))?;
    let n = all.len();
    if n < 24 || &all[n - 16..] != MARK { return Ok((all, None)); }
    let len = u64::from_le_bytes(all[n - 24..n - 16].try_into().unwrap()) as usize;
    let from = (n - 24).checked_sub(len).ok_or("The setup file is damaged. Copy or download it again")?;
    let packed = all[from..n - 24].to_vec();
    all.truncate(from);
    Ok((all, Some(packed)))
}
fn pack(out: &Path, folder: &Path) -> Outcome<()> {
    let (mut program, old) = split_self()?;
    if old.is_some() { return Err("This program already carries the apps".into()); }
    let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    for a in &APPS {
        let b = fs::read(folder.join(a.name).with_extension("exe")).map_err(say(a.name))?;
        z.write_all(&(b.len() as u64).to_le_bytes()).and_then(|_| z.write_all(&b)).map_err(say(a.name))?;
    }
    let packed = z.finish().map_err(say("Packing"))?;
    program.extend_from_slice(&packed); program.extend_from_slice(&(packed.len() as u64).to_le_bytes()); program.extend_from_slice(MARK);
    fs::write(out, program).map_err(say("Writing the setup"))
}
/// Reads everything before anything is written. The checksum at the end of the packed part shows a damaged file.
fn unpack(packed: &[u8]) -> Outcome<Files> {
    let mut all = Vec::new();
    flate2::read::GzDecoder::new(packed).read_to_end(&mut all).map_err(|_| "The setup file is damaged. Copy or download it again".to_string())?;
    let mut rest = &all[..];
    let mut files = Files::new();
    for a in &APPS {
        let (len, more) = rest.split_first_chunk::<8>().ok_or("The setup file is damaged. Copy or download it again")?;
        let len = u64::from_le_bytes(*len) as usize;
        if more.len() < len { return Err("The setup file is damaged. Copy or download it again".into()); }
        files.push((format!("{}.exe", a.name), more[..len].to_vec()));
        rest = &more[len..];
    }
    Ok(files)
}

// ---- Installing ----
/// What came of it. With apps in `open`, nothing was done: they have to be closed first.
#[derive(Serialize, Default)]
pub struct Step { open: Vec<&'static str>, /** Apps whose settings could not be deleted. */ left: Vec<&'static str> }

pub fn install(places: &Places, packed: &[u8], desktop: bool) -> Outcome<Step> {
    let mut files = unpack(packed)?;
    files.push((UNINSTALLER.into(), split_self()?.0));
    let open = open_apps(places);
    if !open.is_empty() { return Ok(Step { open, ..Default::default() }); }
    fs::create_dir_all(&places.apps).map_err(say("The folder for the apps could not be made"))?;
    put(&places.apps, &files)?;
    system::register(places, files.iter().map(|f| f.1.len()).sum())?;
    system::shortcuts(places, desktop)?;
    Ok(Step::default())
}
/// All new files are complete on the disk before the first old one is replaced.
fn put(to: &Path, files: &Files) -> Outcome<()> {
    let fresh = |n: &str| to.join(format!("{n}.new"));
    let written = files.iter().try_for_each(|(n, b)| fs::write(fresh(n), b));
    let done = written.and_then(|_| files.iter().try_for_each(|(n, _)| fs::rename(fresh(n), to.join(n))));
    if done.is_err() { for (n, _) in files { let _ = fs::remove_file(fresh(n)); } }
    done.map_err(say("The apps could not be copied"))
}

/// An open app holds its file. It is never closed from here, as it may have unsaved work.
fn open_apps(places: &Places) -> Vec<&'static str> { APPS.iter().filter(|a| in_use(&places.exe(a))).map(|a| a.name).collect() }
fn in_use(p: &Path) -> bool { p.exists() && fs::OpenOptions::new().write(true).open(p).is_err() }

// ---- Removing ----
fn myself() -> Outcome<PathBuf> { std::env::current_exe().map_err(say("The uninstaller could not find itself")) }
fn check_place(places: &Places) -> Outcome<()> {
    let me = myself()?;
    if me.file_name().is_some_and(|n| n == UNINSTALLER) && me.parent() == Some(&places.apps) { Ok(()) } else { Err("This file removes the installed apps and works only from their folder".into()) }
}
pub fn remove(places: &Places, data: bool) -> Outcome<Step> {
    let me = myself()?;
    let open = open_apps(places);
    if !open.is_empty() { return Ok(Step { open, ..Default::default() }); }
    let gone = |r: io::Result<()>| match r { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) };
    for a in &APPS { gone(fs::remove_file(places.exe(a))).map_err(say(a.name))?; }
    system::remove_shortcuts(places);
    system::unregister(places)?;
    let left = if data { APPS.iter().filter(|a| gone(fs::remove_dir_all(places.data.join(a.data))).is_err()).map(|a| a.name).collect() } else { vec![] };
    // A running program cannot delete its own file, but it can move it, which lets the folder go.
    let away = std::env::temp_dir().join(format!("gridwell-uninstall-{}.exe", std::process::id()));
    if fs::rename(&me, away).is_ok() { let _ = fs::remove_dir(&places.apps); }
    Ok(Step { left, ..Default::default() })
}
