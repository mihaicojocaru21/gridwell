# Shared design for Gridwell, Pagewell and Slidewell

**Direction.** Familiar, quick, native. A person who knows Office finds each command where they expect it.
Chrome is neutral; the only rich thing on screen is the user's own content, and the
start page's miniature templates, which are real drawings of what you get, never placeholders.
Each app has one accent (set `--accent-light` and `--accent-dark` on `:root`; use `--accent`), used for the active tab, selection and the
one primary button. Gridwell mulberry `#a3205f`/`#f0a3c8`, Pagewell petrol `#0b6370`/`#6fc3cf`, Slidewell moss `#3f6f1f`/`#a9d184`.

**Rules.** Use the tokens in `kit.css`; no raw greys. 4px grid. Radius 4 controls, 8 overlays and layers.
Weights 400 and 600 only. Sentence case, no trailing periods on short strings, no exclamation marks, no emoji,
no uppercase labels, no gradients or glows. Light and dark both work; pages, slides and cells stay white in dark.
Labels are the words Office users know (Merge and centre, Format painter). Errors say what happened and what to do.
Every command: tooltip with its shortcut, disabled when it cannot work, keyboard reachable. Text from files goes in
with `textContent`, never `innerHTML`. Motion only answers an action, under 170ms.

**Window.** The header is the title bar, on a solid `--mica` colour, content on a white layer, 32px status bar at the bottom.

**Kit** (`window.Kit`, plain script). Read `kit.js`; the comments above each function are its documentation.
`h, icon, addIcons, menu, flyout, colors, dialog, form, toast, ribbon, backstage, templates, recent, zoomer, pane, invoke`.
Ribbon items: `{id, label, icon, size: 'large'|'small' (omit = icon only), keys, tip, more, toggle, menu, split, flyout}`,
`{type:'combo', options, width, editable}`, `{type:'color', icon, value, none}`, `{type:'gallery', items, show, cols, extra}`,
`{rows: [[...], [...]]}` for two rows of small items, `{element}` for anything else. Large items and galleries are one per column.
Set `ribbon.focusBack` to a function that focuses the document. Selection state goes through `ribbon.set({...})`.

## Menus and one row of buttons

`ribbon(host, { tabs, menus, rename, action, ... })`. With `menus` the window starts with a file name, a menu bar and one row of buttons; the button at the top right switches to the full ribbon (`ribbon.oneRow(false)`), and the choice is remembered.

- `menus`: `[{ label, key, items }]`. Alt+key opens it. An entry is `'-'`, a menu item (`{label, icon, keys, run, items, checked, disabled}`, with `hint` as its name in the shortcut list), or the id of a command: `'bold'`, `'id|Other name'`, `'paste>'` for only the choices of a split button. `items` may be a function, read each time the menu opens
- The app's icon calls `file`, which opens the start page
- `line` on a tab: its row, as groups. A group is an array, or `{ when: () => bool, items }`; call `ribbon.refit()` when the answer changes. An item is an id, `'id|Name'` to show the name too, a full item, or `{ finder: true }` for the search box. Without `line` the row is made from `groups`
- `ribbon.title(name, dirty, saved)` fills the header, `rename: async name => {}` is called after a new name was typed, and `action` is the item at the top right
- `ribbon.show(tab)` shows the row of another tab until its name is clicked again
- `ribbon.shortcuts([[name, keys]])` lists all keys; `ribbon.unplaced()` gives the commands that no menu holds, so run it after adding one
- The main window has no Windows title bar. `winbar` draws its buttons, and elements with `data-tauri-drag-region` move the window. `Kit.looks()` gives the light and dark menu, `Kit.about()` the same with the update button for an options page
