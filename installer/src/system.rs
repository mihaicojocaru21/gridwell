//! Folders, shortcuts and the registry.
use crate::{APPS, App, Outcome, UNINSTALLER, say};
use std::path::{Path, PathBuf};
use windows::{Win32::{System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile}, UI::Shell::{FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SHGetKnownFolderPath, ShellLink}}, core::{GUID, HSTRING, Interface}};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

pub struct Places { pub apps: PathBuf, menu: PathBuf, desktop: PathBuf, pub data: PathBuf, /** What stands before "Software" in the current user's registry. */ keys: String }
impl Places {
    pub fn find(test: Option<PathBuf>) -> Outcome<Places> {
        if let Some(t) = test { return Ok(Places { apps: t.join("Apps"), menu: t.join("Menu"), desktop: t.join("Desktop"), data: t.join("Data"), keys: "Software\\GridwellSetupTest\\".into() }); }
        let data = known(&FOLDERID_LocalAppData)?;
        Ok(Places { apps: data.join("Programs").join("Gridwell"), menu: known(&FOLDERID_Programs)?, desktop: known(&FOLDERID_Desktop)?, data, keys: String::new() })
    }
    pub fn exe(&self, a: &App) -> PathBuf { self.apps.join(a.name).with_extension("exe") }
    pub fn installed(&self) -> bool { APPS.iter().any(|a| self.exe(a).exists()) }
    fn classes(&self) -> String { format!("{}Software\\Classes", self.keys) }
    fn entry(&self) -> String { format!("{}Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Gridwell", self.keys) }
    fn command(&self, a: &App) -> String { format!("\"{}\" \"%1\"", self.exe(a).display()) }
}
fn known(id: &GUID) -> Outcome<PathBuf> {
    unsafe { let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(say("A Windows folder was not found"))?; let s = p.to_string(); CoTaskMemFree(Some(p.0 as _)); s.map(PathBuf::from).map_err(say("A Windows folder was not found")) }
}

/// "Open with" for each file type, and the entry under Installed apps. Default apps stay as they are.
pub fn register(p: &Places, size: usize) -> Outcome<()> {
    let work = || -> windows_registry::Result<()> {
        for a in &APPS {
            let (id, icon) = (format!("{}\\{}.File", p.classes(), a.name), format!("{},0", p.exe(a).display()));
            CURRENT_USER.create(&id)?.set_string("", a.kind)?;
            let k = CURRENT_USER.create(format!("{id}\\Application"))?; k.set_string("ApplicationName", a.name)?; k.set_string("ApplicationIcon", &icon)?;
            CURRENT_USER.create(format!("{id}\\DefaultIcon"))?.set_string("", &icon)?;
            CURRENT_USER.create(format!("{id}\\shell\\open\\command"))?.set_string("", p.command(a))?;
            for t in a.types { CURRENT_USER.create(format!("{}\\.{t}\\OpenWithProgids", p.classes()))?.set_string(format!("{}.File", a.name), "")?; }
        }
        let (k, un) = (CURRENT_USER.create(p.entry())?, p.apps.join(UNINSTALLER));
        k.set_string("DisplayName", "Gridwell, Pagewell and Slidewell")?; k.set_string("DisplayVersion", env!("CARGO_PKG_VERSION"))?; k.set_string("Publisher", "Gridwell")?;
        k.set_string("DisplayIcon", format!("{},0", p.exe(&APPS[0]).display()))?; k.set_string("InstallLocation", p.apps.display().to_string())?;
        k.set_string("UninstallString", format!("\"{}\"", un.display()))?; k.set_string("QuietUninstallString", format!("\"{}\" /S", un.display()))?;
        k.set_u32("NoModify", 1)?; k.set_u32("NoRepair", 1)?; k.set_u32("EstimatedSize", (size / 1024) as u32)
    };
    work().map_err(say("The apps were copied, but Windows could not list them"))?;
    changed(); Ok(())
}
/// Takes out what `register` put in. An entry that now points to another copy of an app is not ours and stays.
pub fn unregister(p: &Places) -> Outcome<()> {
    for a in &APPS {
        let id = format!("{}\\{}.File", p.classes(), a.name);
        if CURRENT_USER.open(format!("{id}\\shell\\open\\command")).and_then(|k| k.get_string("")).is_ok_and(|c| c != p.command(a)) { continue; }
        for t in a.types { if let Ok(k) = CURRENT_USER.options().read().write().open(format!("{}\\.{t}\\OpenWithProgids", p.classes())) { let _ = k.remove_value(format!("{}.File", a.name)); } }
        let _ = CURRENT_USER.remove_tree(id);
    }
    if CURRENT_USER.open(p.entry()).is_ok() { CURRENT_USER.remove_tree(p.entry()).map_err(say("The entry under Installed apps could not be removed"))?; }
    changed(); Ok(())
}
fn changed() { unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None); } }

/// Shortcuts are made through COM, which each thread starts for itself.
fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } }
fn link(folder: &Path, a: &App) -> PathBuf { folder.join(a.name).with_extension("lnk") }
pub fn shortcuts(p: &Places, desktop: bool) -> Outcome<()> {
    com();
    for folder in [Some(&p.menu), desktop.then_some(&p.desktop)].into_iter().flatten() {
        std::fs::create_dir_all(folder).map_err(say("A shortcut could not be made"))?;
        for a in &APPS {
            unsafe {
                let make = || -> windows::core::Result<()> {
                    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    l.SetPath(&HSTRING::from(p.exe(a).as_path()))?; l.SetDescription(&HSTRING::from(a.about))?; l.SetWorkingDirectory(&HSTRING::from(p.apps.as_path()))?;
                    l.cast::<IPersistFile>()?.Save(&HSTRING::from(link(folder, a).as_path()), true)
                };
                make().map_err(say("A shortcut could not be made"))?;
            }
        }
    }
    Ok(())
}
/// A shortcut of the same name that leads elsewhere is the user's own and stays.
pub fn remove_shortcuts(p: &Places) {
    com();
    for folder in [&p.menu, &p.desktop] { for a in &APPS { let l = link(folder, a); if target(&l).is_some_and(|t| t == p.exe(a)) { let _ = std::fs::remove_file(l); } } }
}
fn target(l: &Path) -> Option<PathBuf> {
    if !l.exists() { return None; }
    unsafe {
        let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        s.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(l), windows::Win32::System::Com::STGM_READ).ok()?;
        let mut b = [0u16; 1024]; s.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?])))
    }
}

/// The apps draw their windows with WebView2, which is part of Windows 11.
pub fn has_webview() -> bool {
    const ID: &str = "Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [LOCAL_MACHINE.open(format!("SOFTWARE\\WOW6432Node\\{ID}")), LOCAL_MACHINE.open(format!("SOFTWARE\\{ID}")), CURRENT_USER.open(format!("Software\\{ID}"))].into_iter().flatten().any(|k| k.get_string("pv").is_ok_and(|v| !v.is_empty() && v != "0.0.0.0"))
}
