// Typing: the text box over the cell, help with formulas, the keyboard and the clipboard.

// Changes run one after another, so fast typing can never arrive out of order.
let queue = Promise.resolve();
function change(cmd, args) {
  const run = queue.then(async () => {
    try {
      const reply = await invoke(cmd, args);
      if (reply?.refused) return { ok: false, refused: reply.refused };
      if (reply) { applyStatus(reply); await refresh(); }
      return { ok: true, status: reply };
    } catch (e) { toast(String(e), { error: true }); return { ok: false }; }
  });
  queue = run;
  return run;
}
const act = (what, args) => change('act', { sheet, action: { do: what, ...args } });
/** One of the engine's tasks. Says what was done when there is something to say. */
async function task(what, args) {
  const r = await change('task', { sheet, task: { do: what, ...args } });
  if (r.status?.text) toast(r.status.text);
  return r;
}
/** Changes every selected area in one step. `make` gives the change for one area. */
const every = make => change('several', { sheet, steps: areas().map(make) });
const stepOf = { act: (what, args) => ({ step: 'act', action: { do: what, ...args } }), task: (what, args) => ({ step: 'task', task: { do: what, ...args } }) };
const oneArea = what => { if (more.length) toast(`${what} works on one area at a time`, { error: true }); return !more.length; };
const clearCells = () => more.length ? every(rect => ({ step: 'clear', rect })) : change('clear', { sheet, rect: selection() });
const hideRows = () => more.length ? every(s => stepOf.act('hide', { r0: s.r0, r1: s.r1, hide: true })) : act('hide', { r0: selection().r0, r1: selection().r1, hide: true });
const hideColumns = () => more.length ? every(s => stepOf.task('hide_cols', { c0: s.c0, c1: s.c1, hide: true })) : task('hide_cols', { c0: selection().c0, c1: selection().c1, hide: true });
/** Deletes the rows or columns of every selected area, the last ones first so that the others keep their place. */
function removeAll(rows) {
  const [a, z] = rows ? ['r0', 'r1'] : ['c0', 'c1'], spans = [];
  for (const s of areas().sort((x, y) => x[a] - y[a])) { const l = spans.at(-1); if (l && s[a] <= l[1] + 1) l[1] = Math.max(l[1], s[z]); else spans.push([s[a], s[z]]); }
  if (spans.length === 1) return remove(rows, spans[0][0], spans[0][1] - spans[0][0] + 1);
  return change('several', { sheet, steps: spans.reverse().map(([x, y]) => stepOf.act('delete', { rows, at: x, n: y - x + 1 })) }).then(r => { selectRect({ r0: at.r, r1: at.r, c0: at.c, c1: at.c }); return r; });
}
const format = async patch => { if (chosenShape()) return formatShape(patch); const r = await (more.length ? every(rect => ({ step: 'format', rect, patch })) : change('set_format', { sheet, rect: selection(), patch })); if (r.ok && (patch.wrap || patch.size || patch.font || patch.rotate)) { const s = selection(); fitRows(s.r0, Math.min(s.r1, info.used[0])); } return r; };
const confirmBox = (title, body, label) => dialog({ title, body, buttons: [{ label, value: true, primary: true }, { label: 'Cancel', value: false }] });
const focusGrid = () => edit.focus({ preventScroll: true });

// ---- The text box always has focus, unseen until typing starts, so every keyboard layout works. ----
function begin(text) {
  if (lockedHere(at.r, at.c)) { edit.value = ''; bar.value = current.input; toast('This cell is protected. To change it, choose Review, then Unprotect sheet.', { error: true }); return false; }
  choose(null); hideHint(); reveal(at);
  if (about.spilled) toast(`This cell is filled by the formula in ${name(...about.spilled)}. Change it there.`);
  editing = { ...at, sheet, typed: text === undefined, original: current.input, fmt: current.fmt, area: isOne(selection()) ? null : selection(), more };
  if (text !== undefined) { edit.value = text; bar.value = text; }
  document.body.classList.add('editing');
  $('mode').textContent = text === undefined ? 'Enter' : 'Edit';
  drawSelection();
  return true;
}
function placeEdit() {
  if (editing) return fit();
  // Stays inside the window, where focusing it moves nothing.
  place(edit, clamp(screenX(left[at.c], at.c), 0, Math.max(0, scroll.clientWidth - 60)), clamp(screenY(topOf(at.r), at.r), 0, Math.max(0, scroll.clientHeight - ROW)), 50, ROW);
}
function fit() {
  edit.hidden = sheet !== editing.sheet;
  if (edit.hidden) return;
  const f = editing.fmt || {}, formula = edit.value.startsWith('='), m = mergeAt(editing.r, editing.c) || { r0: editing.r, c0: editing.c, r1: editing.r, c1: editing.c }, [x, y, w, t] = boxOf(m), lines = edit.value.split('\n');
  edit.style.font = `${f.bold && !formula ? '700 ' : ''}${fontPx(f)}px/1.22 ${familyOf(f)}`;
  const need = textWidth(edit.value, f) + 10, room = Math.max(w, scroll.clientWidth - screenX(x, editing.c) - 8), wrap = need > room;
  edit.style.whiteSpace = wrap ? 'pre-wrap' : 'pre';
  const n = wrap ? lines.reduce((k, s) => k + wrapCount(s, f, room - 12), 0) : lines.length;
  place(edit, screenX(x, editing.c) - 1, screenY(y, editing.r) - 1, clamp(need, w + 1, room), Math.max(t + 1, n * fontPx(f) * 1.22 + 5));
}
function stop() {
  const e = editing;
  editing = null; edit.value = ''; edit.hidden = false;
  document.body.classList.remove('editing');
  $('mode').textContent = 'Ready';
  hideSuggest();
  if (sheet !== e.sheet) showSheet(e.sheet);
  at = from = { r: e.r, c: e.c };
  bar.value = current.input;
  focusGrid(); drawSelection();
}
/** Stores what is being typed. False means it was refused and editing goes on. */
async function commit(rect) {
  if (!editing) return true;
  if (editing.busy) return editing.busy;
  const e = editing;
  return e.busy = store(e, edit.value, rect).finally(() => { e.busy = null; });
}
async function store(e, input, rect) {
  if (input === e.original && !e.typed && !rect) { stop(); await refresh(); return true; }
  const args = { sheet: e.sheet, r: e.r, c: e.c, input: closeParens(input), rect: rect || null, force: false };
  const checked = input.startsWith('=') || about.check;
  if (!checked) { stop(); change('set_cell', args); return true; }   // plain values are always accepted, so the next cell is ready at once
  let done = await change('set_cell', args);
  if (done.refused) {
    const { style, title, text } = done.refused, stopHere = style === 'stop';
    const go = await dialog({ title: title || 'This value does not fit the rule for this cell', body: text, buttons: stopHere ? [{ label: 'Try again', value: 'retry', primary: true }, { label: 'Cancel', value: null }] : [{ label: 'Keep it', value: 'keep', primary: true }, { label: 'Try again', value: 'retry' }, { label: 'Cancel', value: null }] });
    if (go === 'keep') done = await change('set_cell', { ...args, force: true });
    else { if (go) { edit.focus(); edit.select(); } else if (editing === e) cancel(); return false; }
  }
  if (!done.ok) { (document.activeElement === bar ? bar : edit).focus(); return false; }
  if (editing === e) { stop(); await refresh(); }
  return true;
}
/** Adds the brackets left open at the end of a formula, as Excel does. */
function closeParens(f) {
  if (!f.startsWith('=')) return f;
  const bare = f.replace(/"(?:[^"]|"")*"?/g, ''), n = bare.split('(').length - bare.split(')').length;
  return n > 0 && (f.split('"').length % 2) ? f.trimEnd() + ')'.repeat(n) : f;
}
function cancel() { stop(); select(); }

function typed(box) {
  if (!editing && !begin()) return;
  editing.point = null;
  if (box === edit) bar.value = edit.value; else edit.value = bar.value;
  fit(); drawRefs(); suggest(box);
}
edit.addEventListener('input', () => { if (chosen !== null) choose(null); typed(edit); });
bar.addEventListener('focus', () => { if (!editing && !begin(current.input)) focusGrid(); });
bar.addEventListener('input', () => typed(bar));
for (const box of [edit, bar]) for (const n of ['click', 'keyup']) box.addEventListener(n, e => { if (editing && !['Escape', 'Enter', 'Tab', 'ArrowUp', 'ArrowDown'].includes(e.key)) suggest(box); });

const activeBox = () => document.activeElement === bar ? bar : edit;
const canPoint = () => { const box = activeBox(); return box.value.startsWith('=') && /[=(,;+\-*/^&<>:]\s*$/.test(box.value.slice(0, box.selectionStart)); };
/** While typing a formula, clicking cells writes their names into it. */
function point(p, extend) {
  const box = activeBox(), v = box.value;
  if (!v.startsWith('=')) return false;
  let start, end;
  if (editing.point) ({ start, end } = editing.point);
  else if (canPoint()) { start = box.selectionStart; end = box.selectionEnd; } else return false;
  const first = extend && editing.point ? editing.point.first : p;
  const text = (sheet === editing.sheet ? '' : quoted(sheets[sheet])) + rectName({ r0: Math.min(first.r, p.r), c0: Math.min(first.c, p.c), r1: Math.max(first.r, p.r), c1: Math.max(first.c, p.c) });
  edit.value = bar.value = v.slice(0, start) + text + v.slice(end);
  box.setSelectionRange(start + text.length, start + text.length);
  editing.point = { start, end: start + text.length, first, last: p };
  fit(); drawRefs(); suggest(box);
  return true;
}
/** F4: goes through A1, $A$1, A$1 and $A1 for the cell name at the caret. */
function cycleRef() {
  const box = activeBox(), ref = refsIn(box.value, editing.sheet).find(x => x.start <= box.selectionStart && x.end >= box.selectionStart);
  if (!ref) return;
  const old = box.value.slice(ref.start, ref.end), cut = old.lastIndexOf('!') + 1, m = old.slice(cut).match(/^(\$?)[A-Z]+(\$?)/i), n = (m[1] ? 1 : 0) + (m[2] ? 2 : 0), [c, r] = { 0: ['$', '$'], 3: ['', '$'], 2: ['$', ''], 1: ['', ''] }[n];
  const text = old.slice(0, cut) + old.slice(cut).replace(/\$?([A-Z]+)\$?(\d+)/gi, (_, a, b) => c + a + r + b);
  edit.value = bar.value = box.value.slice(0, ref.start) + text + box.value.slice(ref.end);
  box.setSelectionRange(ref.start + text.length, ref.start + text.length);
  if (editing.point) editing.point = { ...editing.point, end: ref.start + text.length };
  fit(); drawRefs();
}

// ---- Help with functions ----
let options = [], pickAt = 0, names = [];
const suggestBox = document.body.appendChild(h('div', { id: 'suggest', hidden: true, role: 'listbox' }));
suggestBox.addEventListener('mousedown', e => e.preventDefault());
const hideSuggest = () => { suggestBox.hidden = true; options = []; };
function suggest(box) {
  const v = box.value.slice(0, box.selectionStart);
  if (!v.startsWith('=')) return hideSuggest();
  const bare = v.replace(/"(?:[^"]|"")*"/g, m => '_'.repeat(m.length));
  if (bare.includes('"')) return hideSuggest();
  const word = bare.match(/(?<![\w.$!])([A-Za-z][\w.]*)$/)?.[1].toUpperCase();
  options = word && !editing?.point ? [...names.filter(n => n.name.toUpperCase().startsWith(word)).map(n => ({ name: n.name, text: n.refers })), ...Object.keys(FUNCTIONS).filter(n => n.startsWith(word)).sort((a, b) => a.length - b.length || (a < b ? -1 : 1)).map(n => ({ name: n, text: FUNCTIONS[n].text, fn: true }))].slice(0, 8) : [];
  pickAt = 0;
  if (options.length) drawOptions();
  else {
    // Inside a function: its arguments, with the one being typed in bold.
    const stack = [];
    for (const m of bare.matchAll(/([A-Za-z][\w.]*)?\(|\)|,/g)) { if (m[0] === ')') stack.pop(); else if (m[0] === ',') { if (stack.length) stack.at(-1).n++; } else stack.push({ fn: m[1]?.toUpperCase(), n: 0 }); }
    const { fn, n } = stack.findLast(x => FUNCTIONS[x.fn]) || {}, f = FUNCTIONS[fn];
    if (!f) return hideSuggest();
    const args = f.args.slice(1, -1).split(', ').filter(Boolean), last = args.at(-1) === '…' ? args.length - 1 : args.length - 1, sig = h('div', { class: 'sig' }, fn + '(');
    args.forEach((a, i) => sig.append(i ? ', ' : '', i === Math.min(n, last) ? h('b', {}, a) : a));
    sig.append(')', h('small', {}, f.text));
    suggestBox.replaceChildren(sig);
  }
  suggestBox.hidden = false;
  const b = box.getBoundingClientRect(), y = b.bottom + 4;
  suggestBox.style.left = clamp(b.left, 8, innerWidth - 368) + 'px';
  suggestBox.style.top = (y + suggestBox.offsetHeight > innerHeight - 8 ? b.top - suggestBox.offsetHeight - 4 : y) + 'px';
}
function drawOptions() {
  suggestBox.replaceChildren(...options.map((o, i) => h('button', { tabindex: '-1', role: 'option', 'aria-selected': String(i === pickAt), onclick: () => { pickAt = i; takeOption(); } }, h('span', {}, o.name), h('small', {}, o.text))));
}
function takeOption() {
  const o = options[pickAt], box = activeBox(), start = box.value.slice(0, box.selectionStart).match(/[A-Za-z][\w.]*$/).index, rest = box.value.slice(box.selectionStart), text = o.name + (o.fn && !rest.startsWith('(') ? '(' : '');
  edit.value = bar.value = box.value.slice(0, start) + text + rest;
  box.setSelectionRange(start + text.length, start + text.length);
  fit(); drawRefs(); suggest(box);
}

// ---- Notes, links, rule hints and explained errors, shown at the cell ----
const hint = document.body.appendChild(h('div', { id: 'hint', hidden: true }));
let hintTimer, hovered = '';
const hideHint = () => { clearTimeout(hintTimer); hint.hidden = true; hovered = ''; };
function showHint(r, c, title, text, error) {
  hint.className = error ? 'error' : '';
  hint.replaceChildren(...[title && h('b', {}, title), text].filter(Boolean));
  hint.hidden = false;
  const b = scroll.getBoundingClientRect(), x = b.left + screenX(left[c + 1], c) + 8;
  hint.style.left = (x + hint.offsetWidth > innerWidth - 8 ? b.left + screenX(left[c], c) - hint.offsetWidth - 8 : x) + 'px';
  hint.style.top = clamp(b.top + screenY(topOf(r), r), 8, innerHeight - hint.offsetHeight - 8) + 'px';
}
const linkAt = (r, c) => info.links.find(l => l[0] === r && l[1] === c)?.[2];
function hover(e) {
  if (e.buttons || editing || e.target.closest?.('.chart, .picture, .shape, #findbar, #watch, .dropper, .fold')) return;
  const p = cellAt(e), k = key(p.r, p.c);
  if (k === hovered) return;
  hideHint(); hovered = k;
  const note = info.notes.find(n => n[0] === p.r && n[1] === p.c), link = linkAt(p.r, p.c);
  if (note || link) hintTimer = setTimeout(() => showHint(p.r, p.c, link && !note ? link : null, note ? note[2] : 'Hold Ctrl and click to open'), 250);
}
addEventListener('selected', () => {
  listButton.hidden = true; hideHint();
  if (editing || chosen !== null) return;
  if (about.explain) hintTimer = setTimeout(() => showHint(at.r, at.c, current.text, about.explain, true), 350);
  else if (about.hint) showHint(at.r, at.c, ...about.hint);
  if (about.list) {
    const m = mergeAt(at.r, at.c), c = m ? m.c1 : at.c, r = m ? m.r1 : at.r;
    place(listButton, screenX(left[c + 1], c) + 1, screenY(topOf(r + 1), r) - 20, 18, 19).hidden = false;
  }
});
const listButton = over.appendChild(h('button', { class: 'dropper', hidden: true, tabindex: '-1', 'aria-label': 'Choose from list', onclick: () => pickFromList() }, icon('down')));
scroll.addEventListener('scroll', () => { listButton.hidden = true; });
async function pickFromList() {
  const list = await invoke('choices', { sheet, r: at.r, c: at.c });
  if (!list.length) return toast('The list for this cell is empty');
  menu(listButton.hidden ? { x: innerWidth / 2, y: 200 } : listButton, list.slice(0, 500).map(v => ({ label: v, checked: v === current.text, run: () => change('set_cell', { sheet, r: at.r, c: at.c, input: v, force: false }) })));
}

// ---- Clipboard ----
function onCopy(e, cut) {
  if (editing || e.target !== edit || chosen !== null) return;
  e.preventDefault();
  copyCells(cut);
}
function copyCells(cut) {
  if (cut && !oneArea('Cut')) return;
  const all = areas(), s = sheet, rect = { r0: Math.min(...all.map(a => a.r0)), c0: all[0].c0, r1: Math.max(...all.map(a => a.r1)), c1: all[0].c1 };
  queue = queue.then(async () => {
    try { await invoke('keep_copy', { sheet: s, areas: all, cut }); ants = { sheet: s, rect, cut }; if (sheet === s) drawSelection(); } catch (err) { toast(String(err), { error: true }); }
  });
}
/** Formulas that show the copied cells wherever they are pasted. */
async function pasteLink() {
  if (!ants) return toast('Copy some cells first', { error: true });
  const { rect: a, sheet: s } = ants, to = { r0: at.r, c0: at.c, r1: at.r + a.r1 - a.r0, c1: at.c + a.c1 - a.c0 };
  if (to.r1 >= ROWS || to.c1 >= COLS || (a.r1 - a.r0 + 1) * (a.c1 - a.c0 + 1) > 100000) return toast('The copied cells do not fit there', { error: true });
  const r = await change('several', { sheet, steps: [{ step: 'enter', rect: to, r: to.r0, c: to.c0, input: '=' + (s === sheet ? '' : quoted(sheets[s])) + name(a.r0, a.c0) }] });
  if (r.ok) selectRect(to);
}
async function pasteText(text, special) {
  const { ok, status: st } = await change('paste', { sheet, rect: selection(), text, special: special || null });
  // Cut cells can be pasted once only.
  if (ok && ants?.cut && !special) ants = null;
  if (st?.rect) selectRect(st.rect);
}
async function pasteButton(special) {
  await queue;
  let text = null;
  try { text = (await invoke('clipboard')).text; } catch { /* Then Gridwell's own copy is used. */ }
  pasteText(text || null, special);
}
addEventListener('copy', e => onCopy(e, false));
addEventListener('cut', e => onCopy(e, true));
addEventListener('paste', async e => {
  if (editing || e.target !== edit) return;
  e.preventDefault();
  const file = [...e.clipboardData.files].find(f => /^image\/(png|jpeg|gif)$/.test(f.type)), text = e.clipboardData.getData('text/plain');
  if (!text && file) return addPicture(file);
  if (text) pasteText(text);
});

// ---- Format painter ----
let painting = null;
function paint(keep) { painting = painting ? null : { keep, fmt: current.fmt }; grid.classList.toggle('painting', !!painting); ribbon.set('painter', { on: !!painting }); }
async function paintHere() { const { keep, fmt } = painting; await change('set_format', { sheet, rect: selection(), patch: { all: { num: 'general', ...fmt } } }); if (!keep) paint(); }

// ---- Keyboard ----
const ARROWS = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
let endMode = false, extending = false;
/** F8: the arrow keys and clicks select from the active cell on, without Shift. */
function extendMode(on) { extending = on; $('mode').textContent = on ? 'Extend selection' : 'Ready'; }
addEventListener('keydown', async e => {
  if (e.key === 'Escape' && Kit.popOpen && !editing) { e.preventDefault(); return closePops(); }
  if (e.isComposing || Kit.backOpen || document.querySelector('.k-veil')) return;
  const ctrl = e.ctrlKey && !e.altKey, k = e.key.length === 1 ? e.key.toLowerCase() : e.key, here = e.target === edit || e.target === bar;
  const go = fn => { e.preventDefault(); fn(); };
  if (!here && e.target.matches('input, textarea, select') && !(ctrl && 'sopfhg'.includes(k))) return;
  if (ctrl) {
    const id = { n: 'new', o: 'open', s: e.shiftKey ? 'saveAs' : 'save', p: 'print', f: 'find', h: 'replace', g: 'goto', y: 'redo', z: e.shiftKey ? 'redo' : 'undo' }[k];
    // While typing, undo belongs to the text box.
    if (id && !(editing && (k === 'z' || k === 'y'))) return go(() => run(id));
  }
  if (e.key === 'F12') return go(() => run('saveAs'));
  if (e.key === 'F5' && e.altKey) return go(() => run(e.ctrlKey ? 'refreshAll' : 'pivotRefresh'));
  if (e.key === 'F5') return go(() => run(e.shiftKey ? 'find' : 'goto'));
  if (ctrl && (k === 'w' || e.key === 'F4')) return go(async () => { if (await mayLeave()) invoke('leave'); });
  if (e.key === 'F3' && ctrl && e.shiftKey) return go(() => run('namesFrom'));
  if (e.key === 'F3') return go(() => e.shiftKey ? run('fx') : ctrl ? run('names') : editing ? pasteName() : findNext(1));
  if (e.key === 'F7') return go(() => run('spelling'));
  if (e.key === 'F1' && ctrl) return go(() => ribbon.fold());
  if (e.key === 'F1' && e.altKey) return go(() => e.shiftKey ? run('addSheet') : run('chart:column'));
  if (e.key === 'F11') return go(() => e.shiftKey ? run('addSheet') : run('chart:column'));
  if (ctrl && (e.key === 'PageUp' || e.key === 'PageDown')) return go(() => nextSheet(e.key === 'PageUp' ? -1 : 1));
  if (ctrl && e.shiftKey && k === 'u') return go(tallBar);
  if (!here) return;

  if (editing) {
    if (options.length && !suggestBox.hidden) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') return go(() => { pickAt = (pickAt + (e.key === 'ArrowDown' ? 1 : -1) + options.length) % options.length; drawOptions(); });
      if (e.key === 'Tab') return go(takeOption);
      if (e.key === 'Escape') return go(hideSuggest);
    }
    if (e.key === 'Escape') return go(cancel);
    if (e.key === 'F4') return go(cycleRef);
    if (e.key === 'F2') return go(() => { editing.typed = !editing.typed; editing.point = null; $('mode').textContent = editing.typed ? 'Enter' : 'Edit'; });
    if (e.key === 'F9') return go(async () => { const box = activeBox(), a = box.selectionStart, z = box.selectionEnd, part = a === z ? box.value.slice(1) : box.value.slice(a, z); try { toast(`${part} = ${await invoke('try_formula', { sheet: editing.sheet, r: editing.r, c: editing.c, input: '=' + part })}`); } catch (err) { toast(String(err), { error: true }); } });
    if (ctrl && (k === ';' || k === ':')) return go(() => { document.execCommand('insertText', false, stamp(e.shiftKey)); });
    if (e.key === 'Enter' && e.altKey) return go(() => { const box = activeBox(); box.setRangeText('\n', box.selectionStart, box.selectionEnd, 'end'); typed(box); });
    if (e.key === 'Enter' && ctrl) return go(() => { const s = editing.area || selection(), rest = editing.more, { r, c } = editing, input = closeParens(edit.value); commit(s).then(ok => { if (!ok) return; if (rest.length) change('several', { sheet, steps: rest.map(rect => ({ step: 'enter', rect, r, c, input })) }); selectRect(s); }); });
    const arrow = ARROWS[e.key];
    // While a formula waits for a cell, the arrow keys choose it.
    if (arrow && editing.typed && edit.value.startsWith('=') && (editing.point || canPoint())) return go(() => { const p = editing.point?.last || { r: editing.r, c: editing.c }, q = { r: clamp(p.r + arrow[0], 0, ROWS - 1), c: clamp(p.c + arrow[1], 0, COLS - 1) }; point(q, e.shiftKey); reveal(q); });
    if (e.key !== 'Enter' && e.key !== 'Tab' && !(arrow && editing.typed && !edit.value.startsWith('='))) return;
    e.preventDefault();
    const area = editing.area;
    if (await commit()) { if (area && !arrow) kept = { at, from, area }; step1(e, arrow); }
    return;
  }

  const ext = e.shiftKey || extending, p = ext ? from : at, s = selection();
  if (e.key === 'F8') return go(() => extendMode(!extending));
  if (e.key === 'F10' && e.shiftKey) return go(() => { const [x, y, w, t] = boxOf({ r0: at.r, r1: at.r, c0: at.c, c1: at.c }), b = scroll.getBoundingClientRect(); mainPane.cells.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: b.left + screenX(x, at.c) + w / 2, clientY: b.top + screenY(y, at.r) + t / 2 })); });
  if (e.ctrlKey && e.altKey && !e.getModifierState('AltGraph')) {
    if (k === 'v') return go(() => run('pasteSpecial')); if (k === 'm') return go(() => run('note'));
    if (e.code === 'Equal' || e.code === 'NumpadAdd') return go(() => resizeBy(true)); if (e.code === 'Minus' || e.code === 'NumpadSubtract') return go(() => resizeBy(false));
  }
  if (e.altKey && e.shiftKey && !e.ctrlKey && e.code === 'Digit5') return go(() => run('strike'));
  if (e.altKey && !e.ctrlKey) {
    if (k === '=') return go(autoSum);
    if (k === ';') return go(() => goSpecial('visible'));
    if (e.key === 'ArrowDown') return go(() => about.list ? pickFromList() : info.filter && inside(info.filter.rect, at.r, at.c) ? openFilter(at.c) : null);
    if (e.key === 'PageDown' || e.key === 'PageUp') return go(() => moveTo(at.r, colAt(Math.max(0, left[at.c] + (e.key === 'PageDown' ? 1 : -1) * (scroll.clientWidth - frozen().w)))));
    if (e.shiftKey && (e.key === 'ArrowRight' || e.key === 'ArrowLeft')) return go(() => run(e.key === 'ArrowRight' ? 'group' : 'ungroup'));
    if (e.shiftKey && ARROWS[e.key]) return;
  }
  if (chosenShape() && !ctrl && (e.key === 'Enter' || e.key === 'F2')) return go(() => run('shapeText'));
  if (chosenShape() && ctrl && k === 'd') return go(() => copyShape(chosen.shape));
  if (chosen !== null && (e.key === 'Delete' || e.key === 'Backspace')) return go(deleteChosen);
  if (chosenSlicer() && e.altKey && /^[cs]$/i.test(e.key)) return go(() => slicerRun(e.key.toLowerCase() === 'c' ? 'clear' : 'multi'));
  if (chosen !== null && ARROWS[e.key]) return go(() => nudgeChosen(ARROWS[e.key]));
  if (ARROWS[e.key]) {
    e.preventDefault();
    const [dr, dc] = ARROWS[e.key], m = !e.shiftKey && mergeAt(p.r, p.c);
    if (!ctrl && !endMode) return moveTo(p.r + (dr > 0 && m ? m.r1 - p.r + 1 : dr), p.c + (dc > 0 && m ? m.c1 - p.c + 1 : dc), ext);
    endMode = false;
    await queue;
    const [r, c] = await invoke('jump', { sheet, r: p.r, c: p.c, dr, dc, rows: ROWS, cols: COLS });
    return moveTo(r, c, ext);
  }
  const page = dir => rowAt(Math.max(0, topOf(p.r) + dir * Math.max(ROW, scroll.clientHeight - frozen().h - ROW)));
  const keys = {
    Enter: () => step1(e), Tab: () => step1(e), Escape: () => { extendMode(false); ants = null; if (painting) paint(); choose(null); hideHint(); drawSelection(); },
    PageDown: () => moveTo(page(1), p.c, ext), PageUp: () => moveTo(page(-1), p.c, ext),
    Home: () => moveTo(ctrl ? info.freeze[0] : p.r, info.freeze[1], ext), End: () => ctrl ? moveTo(info.used[0], info.used[1], ext) : (endMode = !endMode),
    Delete: clearCells, Backspace: () => { if (ctrl) return reveal(at); if (e.shiftKey) return moveTo(at.r, at.c); begin(''); suggest(edit); },
    F2: () => { if (e.shiftKey) return run('note'); if (begin(current.input)) { edit.setSelectionRange(edit.value.length, edit.value.length); suggest(edit); } }, F4: () => repeat?.(), F9: () => change('get_status', {}),
  };
  const plain = {
    a: () => { const b = info.used; selectRect(isOne(s) && b[0] + b[1] ? regionOf() : null) ?? selectAll(); }, b: () => run('bold'), i: () => run('italic'), u: () => run('underline'), '2': () => run('bold'), '3': () => run('italic'), '4': () => run('underline'), '5': () => run('strike'),
    '1': () => run('formatCells'), '9': hideRows, '0': hideColumns,
    '+': () => resizeBy(true), '=': () => resizeBy(true), '-': () => resizeBy(false), k: () => run('link'), t: () => run('table'), q: () => run('table'), e: () => run('flash'),
    d: () => fillTowards('down'), r: () => fillTowards('right'), ']': () => goSpecial('ahead'), '\\': () => clearFormats(), '/': () => ribbon.shortcuts(), '.': () => nextCorner(s), l: () => run('table'),
    ';': () => putStamp(false), "'": () => { if (at.r) invoke('get_selected', { sheet, r: at.r - 1, c: at.c, rect: s }).then(x => { begin(x.cell?.input || ''); }); }, '`': () => run('showFormulas'), ' ': () => selectRect({ ...s, r0: 0, r1: MAX_ROWS - 1 }),
    '[': () => { const f = current.input.startsWith('=') && refsIn(current.input, sheet)[0]; if (f && f.on >= 0) go2(f.on, f.s); },
  };
  const shifted = {
    e: () => run('a:center'), r: () => run('a:right'),
    '+': () => resizeBy(true), '=': () => resizeBy(true), ':': () => putStamp(true), ';': () => putStamp(true), l: () => run('filter'), v: () => run('paste:values'), ' ': () => selectAll(), '~': () => format({ num: 'general', decimals: null, code: null }), '!': () => format({ num: 'number', decimals: 2 }), '$': () => format({ num: 'currency', decimals: 2 }), '%': () => format({ num: 'percent', decimals: 0 }),
    '#': () => format({ num: 'date' }), '@': () => format({ num: 'custom', code: 'hh:mm' }), '^': () => format({ num: 'custom', code: '0.00E+00' }), '&': () => format({ border: 'outline' }), '_': () => format({ border: 'none' }), '*': () => selectRect(regionOf()), '(': () => showHidden(true), ')': () => showHidden(false), f: () => run('formatCells'),
    o: () => goSpecial('notes'), '|': () => goSpecial('col_diff'), '"': () => { if (at.r) invoke('get_selected', { sheet, r: at.r - 1, c: at.c, rect: s }).then(x => change('set_cell', { sheet, r: at.r, c: at.c, input: x.cell?.input.startsWith('=') ? x.cell.text : x.cell?.input || '', force: false })); },
    ...Object.fromEntries(['{', '}', '[', ']'].map(b => [b, () => { const back = '{['.includes(b); ask('trace', { r: at.r, c: at.c, back, deep: true }).then(l => { const on = l.filter(t => (back ? t.from : t.to) === sheet).map(t => back ? t.area : { r0: t.r, r1: t.r, c0: t.c, c1: t.c }); if (on.length) selectAreas(on); else toast('No such cells were found on this sheet', { error: true }); }); }])),
  };
  // Digits with Shift give other signs on other keyboards, so the key's place is used as well.
  const signs = { Digit1: '!', Digit4: '$', Digit5: '%', Digit3: '#', Digit2: '@', Digit6: '^', Digit7: '&', Digit8: '*', Digit9: '(', Digit0: ')', Minus: '_', Backquote: '~' };
  const fn = keys[e.key] || (ctrl && (e.shiftKey ? shifted[k] || shifted[signs[e.code]] : plain[k] || (e.code === 'Backquote' && plain['`']))) || (!ctrl && !e.altKey && e.shiftKey && k === ' ' && (() => selectRect({ ...s, c0: 0, c1: COLS - 1 })));
  if (fn) { e.preventDefault(); fn(); }
  else if (ctrl && ['j', 'm'].includes(k)) e.preventDefault();
});
let tabRun = null;
/** Enter and Tab move on; inside a selected area they go round it. */
function step1(e, arrow) {
  const [dr, dc] = arrow || (e.key === 'Tab' ? [0, e.shiftKey ? -1 : 1] : [e.shiftKey ? -1 : 1, 0]), s = selection(), m = mergeAt(at.r, at.c);
  const table = info.lists.findIndex(l => inside(l.rect, at.r, at.c));
  if (e.key === 'Tab' && info.protected && isOne(s)) { const open_ = nextOpen(e.shiftKey ? -1 : 1); if (open_) return moveTo(...open_); }
  // Tab in the last cell of a table adds a row.
  if (e.key === 'Tab' && !e.shiftKey && table >= 0 && isOne(s)) { const l = info.lists[table]; if (at.c === l.rect.c1 && at.r === l.rect.r1 - (l.totals ? 1 : 0)) return task('list_row', { index: table }).then(r => r.status?.rect && selectRect(r.status.rect)); if (at.c === l.rect.c1 && at.r < l.rect.r1) return moveTo(at.r + 1, l.rect.c0); }
  if (arrow || isOne(s)) {
    // After a row filled with Tab, Enter goes back to the column where it began.
    const home = !arrow && dr && tabRun && tabRun.r === at.r && tabRun.c1 === at.c ? tabRun.c0 : null;
    if (!arrow && dc > 0) tabRun = { r: at.r, c0: tabRun && tabRun.r === at.r && tabRun.c1 === at.c ? tabRun.c0 : at.c, c1: at.c + dc }; else tabRun = null;
    return moveTo(at.r + (m && dr > 0 ? m.r1 - m.r0 + 1 : dr), home ?? at.c + (m && dc > 0 ? m.c1 - m.c0 + 1 : dc));
  }
  let { r, c } = at;
  if (dr) { r += dr; if (r > s.r1) { r = s.r0; c = c < s.c1 ? c + 1 : s.c0; } else if (r < s.r0) { r = s.r1; c = c > s.c0 ? c - 1 : s.c1; } }
  else { c += dc; if (c > s.c1) { c = s.c0; r = r < s.r1 ? r + 1 : s.r0; } else if (c < s.c0) { c = s.c1; r = r > s.r0 ? r - 1 : s.r1; } }
  cycle(s, { r, c });
}
/** The next cell that can be filled in on a protected sheet. */
function nextOpen(dir) {
  const l = [...cells.values()].filter(x => x.fmt.unlocked && !hiddenSet.has(x.r) && !hiddenCols.has(x.c)).map(x => [x.r, x.c]).sort((a, b) => a[0] - b[0] || a[1] - b[1]), after = ([r, c]) => r > at.r || r === at.r && c > at.c, before = ([r, c]) => r < at.r || r === at.r && c < at.c;
  return dir > 0 ? l.find(after) || l[0] : l.findLast(before) || l.at(-1);
}
/** Ctrl+. goes round the corners of the selection. */
function nextCorner(s) {
  const l = [[s.r0, s.c0], [s.r0, s.c1], [s.r1, s.c1], [s.r1, s.c0]].filter((p, i, a) => a.findIndex(q => q.join() === p.join()) === i), i = l.findIndex(p => p[0] === at.r && p[1] === at.c), [r, c] = l[(i + 1) % l.length];
  if (l.length > 1) cycle(s, { r, c });
}
/** Moves the active cell inside the selection, keeping the area selected. */
let kept = null;
const plainSelection = selection;
selection = function () { if (kept && kept.at === at && kept.from === from) return kept.area; return plainSelection(); };
function cycle(area, p) { at = p; from = { ...p }; kept = { at, from, area }; reveal(p); drawSelection(); select(); }

const two = n => String(n).padStart(2, '0');
function stamp(time) { const d = new Date(); return time ? `${two(d.getHours())}:${two(d.getMinutes())}` : `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`; }
const putStamp = time => change('set_cell', { sheet, r: at.r, c: at.c, input: stamp(time) });
let repeat = null;
const insert = (rows, i, n) => act('insert', { rows, at: i, n }), remove = (rows, i, n) => act('delete', { rows, at: i, n });
const fillTowards = way => change('fill', { sheet, rect: selection(), way });
/** Inserts or deletes only the selected cells; the ones beside them move. */
const slide = (rows, delete_) => oneArea(delete_ ? 'Delete' : 'Insert') && task('cells', { rect: selection(), rows, delete: delete_ });
/** Ctrl and + or - : works on whole rows or columns when they are selected, and asks for other cells. */
async function resizeBy(add) {
  const s = selection(), cols = wholeCols(s);
  if (cols || wholeRows(s)) return add ? insert(!cols, cols ? s.c0 : s.r0, cols ? s.c1 - s.c0 + 1 : s.r1 - s.r0 + 1) : removeAll(!cols);
  const f = await form({ title: add ? 'Insert' : 'Delete', fields: [{ id: 'how', label: add ? 'What moves' : 'What closes the gap', type: 'select', value: add ? 'down' : 'left', options: add ? [{ value: 'right', label: 'Shift cells right' }, { value: 'down', label: 'Shift cells down' }, { value: 'rows', label: 'Entire row' }, { value: 'cols', label: 'Entire column' }] : [{ value: 'left', label: 'Shift cells left' }, { value: 'up', label: 'Shift cells up' }, { value: 'rows', label: 'Entire row' }, { value: 'cols', label: 'Entire column' }] }] });
  if (!f) return;
  if (f.how === 'rows') return add ? insert(true, s.r0, Math.min(100000, s.r1 - s.r0 + 1)) : removeAll(true);
  if (f.how === 'cols') return add ? insert(false, s.c0, Math.min(1000, s.c1 - s.c0 + 1)) : removeAll(false);
  return slide(f.how === 'down' || f.how === 'up', !add);
}
/** Shows the hidden rows or columns inside and right next to the selection. */
function showHidden(rows) {
  let { r0, r1, c0, c1 } = selection();
  if (rows) { while (hiddenSet.has(r0 - 1)) r0--; while (hiddenSet.has(r1 + 1)) r1++; return act('hide', { r0, r1, hide: false }); }
  while (hiddenCols.has(c0 - 1)) c0--; while (hiddenCols.has(c1 + 1)) c1++;
  return task('hide_cols', { c0, c1, hide: false });
}
/** The block of filled cells around the active one, judged from the cells that were drawn and the used area. */
function regionOf() {
  const full = (r, c) => { const x = cells.get(key(r, c)); return x && (x.kind !== 'empty'); }, s = { r0: at.r, c0: at.c, r1: at.r, c1: at.c };
  for (let again = true; again;) {
    again = false;
    const any = (r0, r1, c0, c1) => { for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) if (full(r, c)) return true; return false; };
    if (s.r0 && any(s.r0 - 1, s.r0 - 1, Math.max(0, s.c0 - 1), s.c1 + 1)) { s.r0--; again = true; }
    if (any(s.r1 + 1, s.r1 + 1, Math.max(0, s.c0 - 1), s.c1 + 1)) { s.r1++; again = true; }
    if (s.c0 && any(Math.max(0, s.r0 - 1), s.r1 + 1, s.c0 - 1, s.c0 - 1)) { s.c0--; again = true; }
    if (any(Math.max(0, s.r0 - 1), s.r1 + 1, s.c1 + 1, s.c1 + 1)) { s.c1++; again = true; }
  }
  // Rows out of view were not looked at: a block that reaches the edge of the drawn part goes on to the end of the data.
  if (s.r1 >= win.r1) s.r1 = info.used[0];
  if (s.r0 <= win.r0) s.r0 = Math.min(s.r0, info.filter?.rect.r0 ?? 0);
  return s;
}
/** What a command that needs a list works on: the selection, or the block around a single cell. */
const listArea = () => { const s = selection(); return isOne(s) ? regionOf() : wholeCols(s) ? { ...s, r1: info.used[0] } : s; };

async function autoSum(fn = 'SUM') {
  if (typeof fn !== 'string') fn = 'SUM';
  if (!await commit()) return;
  await queue;
  const s = selection();
  // With numbers selected, the totals go under them.
  if (!isOne(s) && !wholeRows(s) && !wholeCols(s)) {
    const last = s.r1, below = !cells.get(key(last, s.c0)) || cells.get(key(last, s.c0)).kind === 'empty' ? last : last + 1, top = { ...s, r1: below - 1 };
    if (s.r1 > s.r0) { await change('set_cell', { sheet, r: below, c: s.c0, input: `=${fn}(${name(top.r0, s.c0)}:${name(top.r1, s.c0)})`, rect: { r0: below, r1: below, c0: s.c0, c1: s.c1 } }); return selectRect({ r0: below, r1: below, c0: s.c0, c1: s.c1 }); }
  }
  const a = await invoke('sum_area', { sheet, r: at.r, c: at.c }), ref = a ? rectName(a) : '';
  if (!begin(`=${fn}(${ref})`)) return;
  editing.typed = true; edit.focus();
  edit.setSelectionRange(fn.length + 2, fn.length + 2 + ref.length);
  if (a) editing.point = { start: fn.length + 2, end: fn.length + 2 + ref.length, first: { r: a.r0, c: a.c0 }, last: { r: a.r1, c: a.c1 } };
  suggest(edit);
}
