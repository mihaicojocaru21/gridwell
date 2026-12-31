# Gridwell, Pagewell and Slidewell

Three desktop apps for Windows 11: spreadsheets, documents and presentations. They open and save Excel, Word and PowerPoint files.

The file handling and the formula engine are written in Rust. The windows are HTML, CSS and JavaScript in Tauri, with no build step and no Node.

| App | Files | Engine | Window | Desktop shell |
|---|---|---|---|---|
| Gridwell | .xlsx, .csv | `crates/sheets-engine` | `ui/sheets` | `apps/sheets` |
| Pagewell | .docx | `crates/docs-engine` | `ui/docs` | `apps/docs` |
| Slidewell | .pptx | `crates/slides-engine` | `ui/slides` | `apps/slides` |

Everything works on this computer. The apps use no AI, no cloud and no account. The only time they go online is when you choose Help > Check for updates.

All three apps start with a menu bar and one row of buttons, laid out like Google Sheets, Docs and Slides. Click the file name at the top to rename the file. Alt+/ searches the menus and Ctrl+/ lists the shortcuts. The button at the top right switches to a full ribbon, like the one in Office.

Shared by all three:

- `crates/ooxml`: the zip and XML format behind Office files
- `crates/shell`: the window, recent files, recovery of unsaved work, the clipboard, PDF files, printing and the spelling check (Windows does the checking on this computer)
- `ui/kit`: the ribbon, menus, dialogs, File page and colours. `ui/kit/README.md` explains how to use it


## Worth knowing

- All three: View > Appearance switches between light, dark and the same as Windows
- All three: F7 checks spelling with the checker built into Windows, Ctrl+P opens the print page, and File has Save as PDF. Text, tables, cells and pictures can be copied between the apps and to and from Office
- Gridwell: PivotTables that Excel can refresh, slicers, sparklines, combined and 100% stacked charts, shapes and text boxes, grouping and subtotals, Flash Fill (Ctrl+E), tools that find mistakes in formulas, and 379 functions. Ctrl+click selects several areas
- Pagewell: charts, Compare, citations and bibliography, captions, cross-references, index, mail merge, table formulas, restricted editing, split view. Macros in .docm files are kept and never run
- Slidewell: SmartArt, equations (Alt+=), custom shows, rehearsed timings, motion paths you can draw, merged shapes, editable points, comments with replies

## Commands

Run one: `cargo run -p gridwell` (or `pagewell`, `slidewell`)

Test everything: `cargo test --workspace`

Build the finished apps: `cargo build --release`. They land in `target/release`.

Make the setup: build the finished apps, copy them to this folder as `Gridwell.exe`, `Pagewell.exe` and `Slidewell.exe`, then run `target/release/installer --pack "Gridwell Setup.exe" .`

The setup (`installer`) puts the apps in `%LOCALAPPDATA%\Programs\Gridwell` for the current user, without an administrator. `"Gridwell Setup.exe" /S` installs without windows, and `/desktop` adds desktop shortcuts. Windows lists the apps under Installed apps, where they can be removed. Its window is `ui/setup`, drawn with the shared kit.

## Publishing a version

Help > Check for updates looks at the newest release on GitHub (`crates/shell/src/update.rs`).

1. Raise `version` under `[workspace.package]` in `Cargo.toml`
2. Make the setup as above, but name it `Gridwell-Setup.exe`
3. `gh release create v0.2.0 Gridwell-Setup.exe --notes "What is new"`, with the same version number after the v

The apps install only a file with that name whose checksum matches the one GitHub gives.

## When changing things

To add a spreadsheet function, add it to `crates/sheets-engine/src/functions.rs` and a case to `crates/sheets-engine/tests/formulas.rs`.

After changing a template in `ui/sheets/templates.js`, update `crates/sheets-engine/tests/templates.json`, which the save test reads.

Set the environment variable `OFFICE_TEST` when starting an app from a test. The window then leaves the keyboard alone, and recent files and recovery copies stay apart from the real ones.
