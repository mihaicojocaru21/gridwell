#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The desktop shell: connects the window to the engine and handles files.
use gridwell_engine::{CellInfo, CellView, Chart, Choice, Clip, Done, Entry, FormatPatch, Json, NameView, Plan, Question, Rect, Refusal, Seek, SheetInfo, Stats, Tab, Task, Workbook};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
struct Doc {
    wb: Workbook,
    path: Option<PathBuf>,
    clip: Option<Clip>,
    /// Opened from a CSV file and not saved as a workbook yet.
    unsaved_import: bool,
    /// The version last kept for a crash.
    rescued: u64,
    /// The user has answered the question about unsaved changes.
    leaving: bool,
    /// The name typed for a workbook that has no file yet.
    called: Option<String>,
}
fn is_csv(p: &Path) -> bool { p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) }
impl Doc {
    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| self.called.clone().unwrap_or("Untitled".into()), |n| n.to_string_lossy().into_owned())
    }
}

struct Shared(Mutex<Doc>);
impl Shared {
    // A panic in one command must not lock the user out of their work.
    fn lock(&self) -> MutexGuard<'_, Doc> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
}
type Doc_<'a> = State<'a, Shared>;

/// What the window needs to know after any change.
#[derive(Serialize)]
struct Status { sheets: Vec<String>, tabs: Vec<Tab>, can_undo: bool, can_redo: bool, rect: Option<Rect>, sheet: Option<usize>, name: String, path: Option<PathBuf>, dirty: bool, text: String }

fn status(win: &WebviewWindow, doc: &Doc) -> Status {
    let _ = win.set_title(&format!("{}{} - Gridwell", if doc.wb.is_dirty() { "*" } else { "" }, doc.name()));
    Status { sheets: doc.wb.sheet_names(), tabs: doc.wb.sheet_tabs(), can_undo: doc.wb.can_undo(), can_redo: doc.wb.can_redo(), rect: None, sheet: None, name: doc.name(), path: doc.path.clone(), dirty: doc.wb.is_dirty(), text: String::new() }
}

#[derive(Serialize)]
struct View { cells: Vec<CellView>, info: SheetInfo }
#[derive(Serialize)]
struct Selected { cell: Option<CellView>, stats: Stats, info: CellInfo }

#[tauri::command(async)]
fn get_status(win: WebviewWindow, doc: Doc_) -> Status { status(&win, &doc.lock()) }

#[tauri::command(async)]
fn get_view(doc: Doc_, sheet: usize, rects: Vec<Rect>) -> View {
    let d = doc.lock();
    View { cells: rects.into_iter().flat_map(|r| d.wb.view(sheet, r)).collect(), info: d.wb.sheet_info(sheet) }
}

#[tauri::command(async)]
fn get_selected(doc: Doc_, sheet: usize, r: u32, c: u32, rect: Rect, more: Option<Vec<Rect>>) -> Selected {
    let d = doc.lock();
    let mut areas = more.unwrap_or_default();
    areas.push(rect);
    Selected { cell: d.wb.view(sheet, Rect { r0: r, c0: c, r1: r, c1: c }).pop(), stats: d.wb.stats_of(sheet, &areas), info: d.wb.cell_info((sheet, r, c)) }
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn jump(doc: Doc_, sheet: usize, r: u32, c: u32, dr: i64, dc: i64, rows: u32, cols: u32) -> (u32, u32) {
    doc.lock().wb.jump(sheet, r, c, dr, dc, rows, cols)
}

/// `force` enters a value that the cell's rule warns about. Otherwise the reply says why it was not accepted.
#[derive(Serialize)]
#[serde(untagged)]
enum Entered { Refused { refused: Refusal }, Done(Status) }
#[tauri::command(async)]
fn set_cell(win: WebviewWindow, doc: Doc_, sheet: usize, r: u32, c: u32, input: String, force: Option<bool>, rect: Option<Rect>) -> Result<Entered, String> {
    let mut d = doc.lock();
    d.wb.may_edit(sheet, rect.unwrap_or(Rect { r0: r, c0: c, r1: r, c1: c }))?;
    if force != Some(true) { if let Some(refused) = d.wb.refuses((sheet, r, c), &input) { return Ok(Entered::Refused { refused }); } }
    match rect { Some(a) => d.wb.set_all(sheet, a, (r, c), &input)?, None => d.wb.set((sheet, r, c), &input)? }
    Ok(Entered::Done(status(&win, &d)))
}


#[tauri::command(async)]
fn clear(win: WebviewWindow, doc: Doc_, sheet: usize, rect: Rect) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.may_edit(sheet, rect)?;
    d.wb.clear(sheet, rect)?;
    Ok(status(&win, &d))
}

#[tauri::command(async)]
fn set_format(win: WebviewWindow, doc: Doc_, sheet: usize, rect: Rect, patch: FormatPatch) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.may(sheet, "formatCells")?;
    d.wb.set_format(sheet, rect, &patch)?;
    Ok(status(&win, &d))
}

#[tauri::command(async)]
fn fill(win: WebviewWindow, doc: Doc_, sheet: usize, rect: Rect, way: String) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.may_edit(sheet, rect)?;
    d.wb.fill(sheet, rect, &way)?;
    Ok(status(&win, &d))
}

#[tauri::command(async)]
fn set_width(win: WebviewWindow, doc: Doc_, sheet: usize, col: u32, px: f64) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.may(sheet, "formatColumns")?;
    d.wb.set_width(sheet, col, px)?;
    Ok(status(&win, &d))
}

/// Changes to a sheet that need nothing but its position and a few values.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
enum Action {
    Insert { rows: bool, at: u32, n: u32 },
    Delete { rows: bool, at: u32, n: u32 },
    Hide { r0: u32, r1: u32, hide: bool },
    Freeze { rows: u32, cols: u32 },
    Sort { rect: Rect, col: u32, ascending: bool },
    ToggleFilter { rect: Rect },
    Filter { col: u32, excluded: BTreeSet<String> },
    Autofill { src: Rect, dest: Rect },
    RenameSheet { name: String },
    DeleteSheet,
    SetChart { index: Option<usize>, chart: Chart },
    DeleteChart { index: usize },
}

#[tauri::command(async)]
fn act(win: WebviewWindow, doc: Doc_, sheet: usize, action: Action) -> Result<Status, String> {
    let mut d = doc.lock();
    let rect = perform(&mut d.wb, sheet, action)?;
    Ok(Status { rect, ..status(&win, &d) })
}
fn perform(wb: &mut Workbook, sheet: usize, action: Action) -> Result<Option<Rect>, String> {
    let mut rect = None;
    match &action {
        Action::Freeze { .. } => {}
        Action::Insert { rows, .. } => wb.may(sheet, if *rows { "insertRows" } else { "insertColumns" })?,
        Action::Delete { rows, at, n } => { wb.may(sheet, if *rows { "deleteRows" } else { "deleteColumns" })?; wb.may_drop(sheet, *rows, *at, *n)?; }
        Action::Hide { .. } => wb.may(sheet, "formatRows")?,
        Action::Sort { rect, .. } => { wb.may(sheet, "sort")?; wb.may_edit(sheet, *rect)?; }
        Action::Filter { .. } => wb.may(sheet, "autoFilter")?,
        Action::Autofill { dest, .. } => wb.may_edit(sheet, *dest)?,
        Action::RenameSheet { .. } | Action::DeleteSheet => wb.may_arrange()?,
        Action::SetChart { .. } | Action::DeleteChart { .. } => wb.may(sheet, "objects")?,
        Action::ToggleFilter { .. } => wb.may(sheet, "")?,
    }
    match action {
        Action::Insert { rows, at, n } => wb.insert(sheet, rows, at, n)?,
        Action::Delete { rows, at, n } => wb.delete(sheet, rows, at, n)?,
        Action::Hide { r0, r1, hide } => wb.set_hidden(sheet, r0, r1, hide)?,
        Action::Freeze { rows, cols } => wb.set_freeze(sheet, rows, cols)?,
        Action::Sort { rect: r, col, ascending } => { wb.sort(sheet, r, col, ascending)?; }
        Action::ToggleFilter { rect } => wb.toggle_filter(sheet, rect)?,
        Action::Filter { col, excluded } => wb.set_filter(sheet, col, excluded)?,
        Action::Autofill { src, dest } => { wb.autofill(sheet, src, dest)?; rect = Some(dest); }
        Action::RenameSheet { name } => wb.rename_sheet(sheet, &name)?,
        Action::DeleteSheet => wb.delete_sheet(sheet)?,
        Action::SetChart { index, chart } => wb.set_chart(sheet, index, chart)?,
        Action::DeleteChart { index } => wb.delete_chart(sheet, index)?,
    }
    Ok(rect)
}

/// One of several changes that are undone together, as when several areas are selected.
#[derive(Deserialize)]
#[serde(tag = "step", rename_all = "camelCase")]
enum Step { Format { rect: Rect, patch: FormatPatch }, Clear { rect: Rect }, Enter { rect: Rect, r: u32, c: u32, input: String }, Act { action: Action }, Task { task: Task } }
#[tauri::command(async)]
fn several(win: WebviewWindow, doc: Doc_, sheet: usize, steps: Vec<Step>) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.together((sheet, 0, 0), |wb| {
        for s in steps { match s {
            Step::Format { rect, patch } => { wb.may(sheet, "formatCells")?; wb.set_format(sheet, rect, &patch)?; }
            Step::Clear { rect } => { wb.may_edit(sheet, rect)?; wb.clear(sheet, rect)?; }
            Step::Enter { rect, r, c, input } => { wb.may_edit(sheet, rect)?; wb.set_all(sheet, rect, (r, c), &input)?; }
            Step::Act { action } => { perform(wb, sheet, action)?; }
            Step::Task { task } => { wb.may_do(sheet, &task)?; wb.task(sheet, task)?; }
        } }
        Ok(())
    })?;
    Ok(status(&win, &d))
}

#[tauri::command(async)]
fn filter_choices(doc: Doc_, sheet: usize, col: u32) -> Vec<Choice> { doc.lock().wb.filter_choices(sheet, col) }

/// Questions that change nothing, such as where a text is found.
#[tauri::command(async)]
fn ask(doc: Doc_, sheet: usize, question: Question) -> Result<Json, String> { doc.lock().wb.ask(sheet, question) }

#[tauri::command(async)]
fn words(doc: Doc_, sheet: usize) -> Vec<(u32, u32, String)> { doc.lock().wb.words(sheet) }

#[derive(Serialize)]
struct Replaced { count: usize, shut: usize, status: Status }

#[tauri::command(async)]
fn replace(win: WebviewWindow, doc: Doc_, sheet: usize, text: String, with: String, how: Seek, only: Option<(u32, u32)>) -> Result<Replaced, String> {
    let mut d = doc.lock();
    let (count, shut) = d.wb.substitute(sheet, &text, &with, &how, only)?;
    Ok(Replaced { count, shut, status: status(&win, &d) })
}

#[tauri::command(async)]
fn add_sheet(win: WebviewWindow, doc: Doc_) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.may_arrange()?;
    let sheet = d.wb.add_sheet();
    Ok(Status { sheet: Some(sheet), ..status(&win, &d) })
}

/// `redo` false undoes. The reply says where the change was, so the window can show it.
#[tauri::command(async)]
fn step(win: WebviewWindow, doc: Doc_, redo: bool) -> Status {
    let mut d = doc.lock();
    let at = if redo { d.wb.redo() } else { d.wb.undo() };
    Status { sheet: at.map(|k| k.0), rect: at.map(|(_, r, c)| Rect { r0: r, c0: c, r1: r, c1: c }), ..status(&win, &d) }
}

/// Remembers the cells and puts them on the clipboard: as text, as a table with its looks, and exactly for Excel.
#[tauri::command(async)]
fn keep_copy(doc: Doc_, sheet: usize, areas: Vec<Rect>, cut: bool) -> Result<(), String> {
    let clip = {
        let d = doc.lock();
        if cut { for a in &areas { d.wb.may_edit(sheet, *a)?; } }
        d.wb.copy_areas(sheet, &areas, cut)?
    };
    let mut forms = vec![("text", clip.text.clone().into_bytes())];
    // Beyond this other programs get the plain text, which is quick at any size.
    if clip.cells() <= 200_000 {
        forms.push((OWN, clip.to_own()));
        forms.push((EXCEL, clip.to_excel()));
        forms.push(("HTML Format", shell::clipboard::html(&clip.to_html())));
    }
    doc.lock().clip = Some(clip);
    shell::clipboard::write(&forms)
}
const OWN: &str = "Gridwell cells";
const EXCEL: &str = "XML Spreadsheet";

#[derive(Deserialize)]
#[serde(default)]
struct Special { what: String, op: String, transpose: bool, skip: bool }
impl Default for Special { fn default() -> Self { Special { what: "all".into(), op: String::new(), transpose: false, skip: false } } }

/// Pastes Gridwell's own copy when the clipboard still holds it, otherwise the plain text.
#[tauri::command(async)]
fn paste(win: WebviewWindow, doc: Doc_, sheet: usize, rect: Rect, text: Option<String>, special: Option<Special>) -> Result<Status, String> {
    // Cells from another window or from Excel come with their looks and exact values.
    let other = || shell::clipboard::read(OWN).and_then(|b| Clip::from_own(&b)).or_else(|| shell::clipboard::read(EXCEL).and_then(|b| Clip::from_excel(&b)));
    let mut d = doc.lock();
    let plain = |s: &str| s.replace("\r\n", "\n");
    let own = d.clip.clone().filter(|c| text.as_ref().is_none_or(|t| plain(&c.text) == plain(t))).or_else(|| text.as_ref().and_then(|_| other()));
    if d.wb.is_protected(sheet) {
        let (rows, cols) = own.as_ref().map_or_else(|| text.as_deref().map_or((1, 1), |t| (t.trim_end().lines().count().max(1) as u32, t.lines().map(|l| l.split('\t').count()).max().unwrap_or(1) as u32)), Clip::size);
        let (rows, cols) = if special.as_ref().is_some_and(|s| s.transpose) { (cols, rows) } else { (rows, cols) };
        d.wb.may_edit(sheet, Rect { r1: rect.r1.max(rect.r0 + rows - 1), c1: rect.c1.max(rect.c0 + cols - 1), ..rect })?;
    }
    let rect = match (own, special) {
        (Some(clip), Some(s)) => d.wb.paste_special(&clip, sheet, rect, &s.what, &s.op, s.transpose, s.skip)?,
        (Some(clip), None) => {
            let r = d.wb.paste(&clip, sheet, rect)?;
            if clip.is_cut() { d.clip = None; }
            r
        }
        (None, _) => d.wb.paste_text(&text.ok_or("Copy some cells first.")?, sheet, rect.r0, rect.c0)?,
    };
    Ok(Status { rect: Some(rect), ..status(&win, &d) })
}

#[tauri::command(async)]
fn clipboard() -> shell::clipboard::Held { shell::clipboard::held() }

#[tauri::command(async)]
fn task(win: WebviewWindow, doc: Doc_, sheet: usize, task: Task) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.may_do(sheet, &task)?;
    let Done { text, sheet, area } = d.wb.task(sheet, task)?;
    Ok(Status { text, sheet, rect: area, ..status(&win, &d) })
}

#[tauri::command(async)]
fn try_formula(doc: Doc_, sheet: usize, r: u32, c: u32, input: String) -> Result<String, String> { doc.lock().wb.try_formula((sheet, r, c), &input) }
#[tauri::command(async)]
fn choices(doc: Doc_, sheet: usize, r: u32, c: u32) -> Vec<String> { doc.lock().wb.choices((sheet, r, c)).unwrap_or_default() }
#[tauri::command(async)]
fn pivot_items(doc: Doc_, sheet: usize, index: usize, field: usize) -> Vec<Entry> { doc.lock().wb.pivot_items(sheet, index, field) }
#[tauri::command(async)]
fn names(doc: Doc_) -> Vec<NameView> { doc.lock().wb.names() }
#[tauri::command(async)]
fn longest(doc: Doc_, sheet: usize, rect: Rect, rows: bool) -> Vec<CellView> { doc.lock().wb.longest(sheet, rect, rows) }
#[tauri::command(async)]
fn sort_area(doc: Doc_, sheet: usize, col: u32) -> Result<(Rect, bool), String> { doc.lock().wb.sort_area(sheet, col) }
#[tauri::command(async)]
fn sum_area(doc: Doc_, sheet: usize, r: u32, c: u32) -> Option<Rect> { doc.lock().wb.sum_area(sheet, r, c) }

/// Pictures cross to the window and back as raw bytes.
#[tauri::command(async)]
fn picture(doc: Doc_, sheet: usize, index: usize) -> tauri::ipc::Response { tauri::ipc::Response::new(doc.lock().wb.picture(sheet, index).map(|p| p.to_vec()).unwrap_or_default()) }
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn add_picture(win: WebviewWindow, doc: Doc_, sheet: usize, r: u32, c: u32, name: String, data: Vec<u8>, w: u32, h: u32) -> Result<Status, String> {
    let mut d = doc.lock();
    d.wb.may(sheet, "objects")?;
    d.wb.add_picture(sheet, r, c, &name, data, w, h)?;
    Ok(status(&win, &d))
}

// ---- Files. The document is never locked while a dialog is open. ----
// The window asks about unsaved changes before it calls these.

fn replace_doc(win: &WebviewWindow, doc: &Shared, new: Doc) -> Status {
    let mut d = doc.lock();
    *d = new;
    shell::drop_rescue(win.app_handle(), "xlsx");
    status(win, &d)
}

#[tauri::command(async)]
fn new_file(win: WebviewWindow, doc: Doc_, plan: Option<Plan>) -> Result<Status, String> {
    let wb = plan.map_or(Ok(Workbook::default()), Workbook::from_plan)?;
    Ok(replace_doc(&win, &doc, Doc { wb, ..Doc::default() }))
}
/// The first screen of a template, worked out for its picture on the File page.
#[tauri::command(async)]
fn preview(plan: Plan) -> Result<View, String> {
    let wb = Workbook::from_plan(plan)?;
    Ok(View { cells: wb.view(0, Rect { r0: 0, c0: 0, r1: 40, c1: 16 }), info: wb.sheet_info(0) })
}

fn read(path: &Path) -> Result<Doc, String> {
    // A CSV file holds values only, so it opens as a new workbook to be saved as Excel.
    let csv = is_csv(path) || path.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsv") || e.eq_ignore_ascii_case("txt"));
    let wb = if csv { Workbook::open_csv(path)? } else { Workbook::open(path)? };
    Ok(Doc { wb, path: Some(if csv { path.with_extension("xlsx") } else { path.into() }), unsaved_import: csv, ..Doc::default() })
}

#[tauri::command(async)]
fn open_file(win: WebviewWindow, doc: Doc_, path: Option<PathBuf>) -> Result<Option<Status>, String> {
    let path = match path {
        Some(p) => p,
        None => {
            let Some(file) = win.dialog().file().set_parent(&win).add_filter("Spreadsheets", &["xlsx", "xlsm", "csv", "tsv", "txt"]).blocking_pick_file() else { return Ok(None) };
            file.into_path().map_err(|e| e.to_string())?
        }
    };
    if !path.exists() { return Err(format!("{} no longer exists. It may have been moved or deleted.", path.display())); }
    let new = read(&path)?;
    shell::remember(win.app_handle(), &path);
    Ok(Some(replace_doc(&win, &doc, new)))
}

/// `kind` csv writes the current sheet as text and leaves the workbook as it is.
#[tauri::command(async)]
fn save_file(win: WebviewWindow, doc: Doc_, choose: bool, sheet: usize, path: Option<PathBuf>, kind: Option<String>) -> Result<Option<Status>, String> {
    let csv = kind.as_deref() == Some("csv");
    let (blank, known, name, fresh) = { let d = doc.lock(); (d.path.is_none(), d.path.clone().filter(|_| !choose && !csv && !d.unsaved_import), d.name(), d.unsaved_import) };
    let path = match path.or(known) {
        Some(p) => p,
        None => {
            let stem = if blank { name.clone() } else { Path::new(&name).file_stem().map_or(name.clone(), |s| s.to_string_lossy().into_owned()) };
            let dialog = win.dialog().file().set_parent(&win);
            let dialog = if csv { dialog.set_file_name(format!("{stem}.csv")).add_filter("CSV, this sheet only", &["csv"]) }
                else { dialog.set_file_name(if blank || fresh { format!("{stem}.xlsx") } else { format!("{stem} copy.xlsx") }).add_filter("Excel workbook", &["xlsx"]) };
            let Some(file) = dialog.blocking_save_file() else { return Ok(None) };
            let p = file.into_path().map_err(|e| e.to_string())?;
            let end = if csv { "csv" } else { "xlsx" };
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(end) || !csv && e.eq_ignore_ascii_case("xlsm")) { p } else { let mut s = p.into_os_string(); s.push(format!(".{end}")); s.into() }
        }
    };
    let mut d = doc.lock();
    if csv { d.wb.save_csv(sheet, &path)?; return Ok(Some(status(&win, &d))); }
    d.wb.save(&path)?;
    d.path = Some(path.clone());
    d.unsaved_import = false;
    shell::remember(win.app_handle(), &path);
    shell::drop_rescue(win.app_handle(), "xlsx");
    Ok(Some(status(&win, &d)))
}

/// Renames the file, or names a workbook that has not been saved yet.
#[tauri::command(async)]
fn rename_file(app: AppHandle, win: WebviewWindow, doc: Doc_, name: String) -> Result<Status, String> {
    let mut d = doc.lock();
    match d.path.clone().filter(|p| p.exists() && !d.unsaved_import) {
        Some(p) => d.path = Some(shell::rename(&app, &p, &name)?),
        None if d.unsaved_import => { let n = shell::named(&name, "a.xlsx")?; d.path = d.path.take().map(|p| p.with_file_name(n)); }
        None => { d.called = Some(shell::named(&name, "")?); d.path = None; }
    }
    Ok(status(&win, &d))
}

#[derive(Serialize)]
struct Start { status: Status, opened: bool, error: Option<String>, recent: Vec<shell::Recent>, rescues: Vec<shell::Rescue> }
/// What the window shows first: the file it was started with, or the File page.
#[tauri::command(async)]
fn start(win: WebviewWindow, doc: Doc_, first: State<'_, First>) -> Start {
    let app = win.app_handle();
    let mut error = None;
    // Reloading the window must not open the file again over changed work.
    let file = first.0.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(p) = file {
        match read(&p) { Ok(new) => { shell::remember(app, &p); *doc.lock() = new; } Err(e) => error = Some(format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy())) }
    }
    let d = doc.lock();
    Start { status: status(&win, &d), opened: d.path.is_some() || d.wb.is_dirty(), error, recent: shell::recent(app), rescues: shell::rescues(app) }
}
#[tauri::command(async)]
fn recent(app: AppHandle) -> Vec<shell::Recent> { shell::recent(&app) }

/// Keeps a copy of unsaved work. Called every 20 seconds; writes only when something changed.
#[tauri::command(async)]
fn rescue(app: AppHandle, doc: Doc_) -> Result<bool, String> {
    let (wb, name, path, version) = {
        let d = doc.lock();
        if !d.wb.is_dirty() || d.rescued == d.wb.version() { return Ok(false); }
        // A copy that shares its cells, so that typing goes on while the file is written.
        (d.wb.snapshot(), d.name(), d.path.clone(), d.wb.version())
    };
    shell::keep_rescue(&app, "xlsx", &name, path.as_deref(), &wb.to_bytes()?)?;
    let mut d = doc.lock();
    // Saved in the meantime: the copy is not needed after all.
    if d.wb.is_dirty() { d.rescued = version; } else { shell::drop_rescue(&app, "xlsx"); }
    Ok(true)
}
#[tauri::command(async)]
fn take_rescue(win: WebviewWindow, doc: Doc_, file: PathBuf, keep: bool) -> Result<Option<Status>, String> {
    let app = win.app_handle();
    let Some(r) = shell::rescues(app).into_iter().find(|r| r.file == file) else { return Err("That work is no longer there.".into()) };
    if !keep { shell::forget_rescue(&r.file); return Ok(None); }
    let mut wb = Workbook::open(&r.file)?;
    wb.mark_unsaved();
    let s = replace_doc(&win, &doc, Doc { wb, path: r.path, ..Doc::default() });
    shell::forget_rescue(&r.file);
    Ok(Some(s))
}
/// Closes the window; the user has saved or chosen not to.
#[tauri::command(async)]
fn leave(win: WebviewWindow, doc: Doc_) {
    doc.lock().leaving = true;
    shell::drop_rescue(win.app_handle(), "xlsx");
    let _ = win.close();
}

struct First(Mutex<Option<PathBuf>>);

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
        .manage(Shared(Mutex::new(Doc::default())))
        .manage(First(Mutex::new(shell::file_argument())))
        .setup(|app| { shell::window(app.handle(), "main", "sheets/index.html", "Gridwell")?; Ok(()) })
        .invoke_handler(tauri::generate_handler![words, shell::look::appearance, shell::update::check_update, shell::update::install_update, shell::spell::spell_languages, shell::spell::spell_check, shell::spell::spell_suggest, shell::spell::spell_learn, several, pick_pdf, make_pdf, printers, print_page, print_paper, clipboard, 
            get_status, get_view, get_selected, jump, set_cell, clear, set_format, fill, set_width, add_sheet, act, task, filter_choices, ask, replace, step,
            keep_copy, paste, try_formula, choices, pivot_items, names, longest, sum_area, sort_area, picture, add_picture, new_file, preview, open_file, save_file, rename_file, start, recent, rescue, take_rescue, leave
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let doc = window.state::<Shared>();
                let d = doc.lock();
                if d.wb.is_dirty() && !d.leaving { api.prevent_close(); let _ = window.emit("ask-close", ()); }
            }
        })
        .run(tauri::generate_context!())
        .expect("Gridwell could not start");
}
