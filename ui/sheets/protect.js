// Protecting sheets and the workbook.
const ALLOW = [['selectLockedCells', 'Select locked cells'], ['selectUnlockedCells', 'Select unlocked cells'], ['formatCells', 'Format cells'], ['formatColumns', 'Format columns'], ['formatRows', 'Format rows'], ['insertColumns', 'Insert columns'], ['insertRows', 'Insert rows'], ['insertHyperlinks', 'Insert links'], ['deleteColumns', 'Delete columns'], ['deleteRows', 'Delete rows'], ['sort', 'Sort'], ['autoFilter', 'Use filters and slicers'], ['pivotTables', 'Use PivotTables'], ['objects', 'Change charts, pictures and notes'], ['scenarios', 'Edit scenarios']];
const lockedHere = (r, c) => info.protected && !cells.get(key(r, c))?.fmt.unlocked;
async function askPassword(title) { const f = await form({ title, ok: 'Unprotect', fields: [{ id: 'a', label: 'Password', type: 'password' }] }); return f && f.a; }
/** Takes a protection off, asking for its password only when it has one. */
async function unprotect(what, title, done) {
  await queue;
  let password = '';
  for (;;) {
    try { applyStatus(await invoke('task', { sheet, task: { do: what, on: false, password } })); await refresh(); return toast(done); }
    catch (e) { if (String(e) !== 'password') { toast(String(e), { error: true }); if (!password) return; } }
    password = await askPassword(title);
    if (!password) return;
  }
}
async function protectSheet() {
  if (info.protected) return unprotect('protect', 'Unprotect sheet', 'The sheet can be changed again');
  const ticks_ = ALLOW.map(([k, label], i) => Object.assign(tick(label, i < 2), { k })), a = h('input', { class: 'k-field', type: 'password', autocomplete: 'new-password' });
  const ok = await dialog({ title: 'Protect sheet', body: h('div', { class: 'page', style: { minHeight: 0 } }, h('p', {}, 'Locked cells cannot be changed. To leave some cells open, unlock them first with Format cells, Protection.'), field('Password, if you want one', a), field('Everyone can still', h('div', { class: 'pick', style: { height: '196px', padding: '4px 12px' } }, ticks_))), buttons: [{ label: 'Protect', value: true, primary: true }, { label: 'Cancel', value: false }] });
  if (!ok) return;
  if (a.value && await askAgain(a.value) === null) return;
  const r = await task('protect', { on: true, allow: ticks_.filter(t => t.box.checked).map(t => t.k), password: a.value });
  if (r.ok) toast('Locked cells on this sheet can no longer be changed');
}
async function askAgain(first) {
  const f = await form({ title: 'Confirm password', intro: 'A lost password cannot be brought back', fields: [{ id: 'a', label: 'Type the password again', type: 'password' }] });
  if (f && f.a !== first) { toast('The two passwords are not the same', { error: true }); return null; }
  return f;
}
async function protectBook() {
  if (info.shut) return unprotect('protect_book', 'Unprotect workbook', 'Sheets can be added, moved and deleted again');
  const f = await form({ title: 'Protect workbook', intro: 'Sheets can no longer be added, deleted, renamed, moved, hidden or shown', ok: 'Protect', fields: [{ id: 'a', label: 'Password, if you want one', type: 'password' }] });
  if (!f || f.a && await askAgain(f.a) === null) return;
  const r = await task('protect_book', { on: true, password: f.a });
  if (r.ok) toast('The sheets of this workbook can no longer be rearranged');
}
const protectCommands = { protect: () => protectSheet(), protectBook: () => protectBook(), lockCell: () => format({ unlocked: !current.fmt.unlocked }) };
