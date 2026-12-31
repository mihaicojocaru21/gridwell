//! Spelling with the checker that Windows has. It works on this computer, and nothing is sent anywhere.
use windows::{core::{HSTRING, PWSTR}, Win32::{Globalization::*, System::Com::*}};

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Miss { pub at: u32, pub len: u32, /// A word that Windows is sure about, or "" where a repeated word should go.
    pub fix: Option<String> }
#[derive(serde::Serialize)]
pub struct Languages { pub all: Vec<String>, pub usual: String }

/// Runs on a thread of its own, since the window's thread has another kind of COM.
fn with<T: Send + 'static>(f: impl FnOnce(&ISpellCheckerFactory) -> windows::core::Result<T> + Send + 'static) -> Result<T, String> {
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let r = CoCreateInstance::<_, ISpellCheckerFactory>(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER).and_then(|x| f(&x));
        CoUninitialize();
        r
    }).join().map_err(|_| "The spelling checker stopped.".to_string())?.map_err(|e| format!("Windows could not check the spelling. {}", e.message()))
}
fn strings(e: &IEnumString) -> Vec<String> {
    let mut out = vec![];
    loop {
        let (mut s, mut n) = ([PWSTR::null()], 0);
        unsafe { let _ = e.Next(&mut s, Some(&mut n)); if n == 0 || s[0].is_null() { return out; } out.push(s[0].to_string().unwrap_or_default()); CoTaskMemFree(Some(s[0].0 as _)); }
    }
}
unsafe fn take(s: PWSTR) -> String { unsafe { let t = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0 as _)); t } }

/// The languages that Windows can check here, and the one it is set to.
pub fn languages() -> Result<Languages, String> {
    with(|f| unsafe {
        let all = strings(&f.SupportedLanguages()?);
        let mut b = [0u16; 85];
        let n = GetUserDefaultLocaleName(&mut b).max(1) as usize;
        let own = String::from_utf16_lossy(&b[..n - 1]);
        let part = own.split('-').next().unwrap_or("en").to_string();
        let usual = all.iter().find(|l| l.eq_ignore_ascii_case(&own)).or_else(|| all.iter().find(|l| l.split('-').next() == Some(&part))).or_else(|| all.iter().find(|l| *l == "en-US")).or(all.first()).cloned().unwrap_or_default();
        Ok(Languages { all, usual })
    })
}
/// The mistakes in each text. Places count as JavaScript counts them.
pub fn check(lang: String, texts: Vec<String>) -> Result<Vec<Vec<Miss>>, String> {
    with(move |f| unsafe {
        let c = f.CreateSpellChecker(&HSTRING::from(lang))?;
        texts.iter().map(|t| {
            let (mut out, e) = (vec![], c.Check(&HSTRING::from(t.as_str()))?);
            let mut x = None;
            while e.Next(&mut x).is_ok() {
                let Some(m) = x.take() else { break };
                let fix = match m.CorrectiveAction()? { CORRECTIVE_ACTION_REPLACE => Some(take(m.Replacement()?)), CORRECTIVE_ACTION_DELETE => Some(String::new()), _ => None };
                out.push(Miss { at: m.StartIndex()?, len: m.Length()?, fix });
            }
            Ok(out)
        }).collect()
    })
}
pub fn suggest(lang: String, word: String) -> Result<Vec<String>, String> {
    with(move |f| unsafe { let mut l = strings(&f.CreateSpellChecker(&HSTRING::from(lang))?.Suggest(&HSTRING::from(word.as_str()))?); l.retain(|w| *w != word); l.truncate(8); Ok(l) })
}
/// Puts a word in the user's own Windows dictionary, as the marks under words do.
pub fn learn(lang: String, word: String) -> Result<(), String> { with(move |f| unsafe { f.CreateSpellChecker(&HSTRING::from(lang))?.Add(&HSTRING::from(word)) }) }

#[tauri::command(async)] pub fn spell_languages() -> Result<Languages, String> { languages() }
#[tauri::command(async)] pub fn spell_check(lang: String, texts: Vec<String>) -> Result<Vec<Vec<Miss>>, String> { check(lang, texts) }
#[tauri::command(async)] pub fn spell_suggest(lang: String, word: String) -> Result<Vec<String>, String> { suggest(lang, word) }
#[tauri::command(async)] pub fn spell_learn(lang: String, word: String) -> Result<(), String> { learn(lang, word) }

#[cfg(test)]
mod tests {
    #[test]
    fn finds_mistakes() {
        let l = super::languages().unwrap();
        if !l.all.iter().any(|x| x == "en-US") { return; }
        let m = super::check("en-US".into(), vec!["This sentense is is short 😀 wrng".into(), "Fine".into()]).unwrap();
        assert_eq!(m[0].iter().map(|x| (x.at, x.len)).collect::<Vec<_>>(), [(5, 8), (17, 2), (29, 4)]);
        assert!(m[1].is_empty());
        assert!(super::suggest("en-US".into(), "sentense".into()).unwrap().contains(&"sentence".to_string()));
    }
}
