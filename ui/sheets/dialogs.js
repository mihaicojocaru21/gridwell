// Dialogs. Each reads the selection, asks, and sends one command.
const field = (label, el) => h('label', { class: 'k-label' }, h('span', {}, label), el);
const pickOne = (options, value, on) => { const s = h('select', { class: 'k-field', onchange: () => on?.(s.value) }, options.map(o => h('option', { value: String(o.value ?? o[0]) }, o.label ?? o[1]))); s.value = String(value); return s; };
const tick = (label, on, change_) => { const i = h('input', { type: 'checkbox', checked: !!on, onchange: () => change_?.(i.checked) }); return Object.assign(h('label', { class: 'k-check' }, i, label), { box: i }); };
/** Reads a range typed in a dialog; says what is wrong when it is not one. */
function rangeFrom(text) { const s = parseRect(text.replace(/^=/, '').replace(/^.*!/, '')); if (!s) toast(`“${text}” is not a range. Type something like A1:C10.`, { error: true }); return s; }
const headingNames = async (s, on = sheet) => { const v = await invoke('get_view', { sheet: on, rects: [{ ...s, r1: s.r0 }] }), by = new Map(v.cells.map(c => [c.c, c.text])); return Array.from({ length: Math.min(200, s.c1 - s.c0 + 1) }, (_, i) => ({ value: s.c0 + i, heading: by.get(s.c0 + i) || '', label: by.get(s.c0 + i) || `Column ${colName(s.c0 + i)}` })); };

// ---- Format cells ----
async function formatDialog(first = 'Number') {
  const f = { ...current.fmt }, patch = {}, set = p => { Object.assign(patch, p); Object.assign(f, p); draw(); };
  const sample = h('div', { class: 'sample' }), raw = current.kind === 'number' ? current.input : null;
  const swatch = (label, k, none) => { const b = h('button', { type: 'button', class: 'k-btn', style: { width: '100%', justifyContent: 'flex-start' } }), show = () => b.replaceChildren(h('i', { style: { width: '16px', height: '16px', borderRadius: '3px', boxShadow: 'inset 0 0 0 1px rgb(128 128 128 / .5)', background: f[k] ? '#' + f[k] : 'transparent' } }), f[k] ? '#' + f[k] : none); b.onclick = () => Kit.colors(b, { value: f[k] && '#' + f[k], none, pick: c => { set({ [k]: hex(c) }); show(); } }); show(); return field(label, b); };
  const CODES = { Number: ['0', '0.00', '#,##0', '#,##0.00', '#,##0;[Red]-#,##0', '#,##0.00;[Red]-#,##0.00', '0.00E+00'], Date: ['yyyy-mm-dd', 'dd/mm/yyyy', 'dd.mm.yyyy', 'd mmm yyyy', 'd mmmm yyyy', 'dddd, d mmmm yyyy', 'mmm yyyy'], Time: ['hh:mm', 'hh:mm:ss', 'h:mm AM/PM', '[h]:mm:ss', 'dd/mm/yyyy hh:mm'], Percentage: ['0%', '0.0%', '0.00%'], Fraction: ['# ?/?', '# ??/??', '# ?/2', '# ?/4', '# ?/100'], Scientific: ['0.00E+00', '##0.0E+0'], Text: ['@'], Custom: ['General', '0.00', '#,##0', '#,##0.0,"k"', '0.0,,"M"', '00000', '"Nr. "0', '+0;-0;0', 'yyyy-mm-dd hh:mm'] };
  const pages = {
    Number: () => {
      const kind = f.num === 'custom' ? Object.keys(CODES).find(k => CODES[k].includes(f.code)) || (/_-\$|_-\*/.test(f.code) ? 'Accounting' : 'Custom') : { number: 'Number', currency: 'Currency', percent: 'Percentage', date: 'Date' }[f.num] || 'General', right = h('div', { class: 'page', style: { minHeight: 0 } });
      const places_ = () => field('Decimal places', h('input', { class: 'k-field', type: 'number', min: '0', max: '10', value: String(f.decimals ?? 2), oninput: e => set({ decimals: clamp(+e.target.value || 0, 0, 10) }) }));
      const codes = k => h('div', { class: 'pick', style: { height: '176px' } }, CODES[k].map(c => h('button', { type: 'button', 'aria-selected': String(f.code === c), onclick: e => { set(c === 'General' ? { num: 'general', code: null, decimals: null } : { num: 'custom', code: c }); for (const b of e.target.parentElement.children) b.ariaSelected = String(b === e.target); right.querySelector('input.code') && (right.querySelector('input.code').value = c); } }, c)));
      const show = k => {
        if (k === 'General') right.replaceChildren(h('p', { class: 'quiet-text' }, 'Shows numbers as they were typed'));
        else if (k === 'Number') right.replaceChildren(places_(), tick('Use thousands separator', f.num !== 'custom', on => set(on ? { num: 'number', code: null } : { num: 'custom', code: '0' + ((f.decimals ?? 2) ? '.' + '0'.repeat(f.decimals ?? 2) : '') })), codes(k));
        else if (k === 'Currency' || k === 'Accounting') { const sym = pickOne(['$', '€', '£', '¥', 'lei', 'kr', 'zł', 'CHF'].map(s => [s, s]), f.symbol || '$', go); function go() { const d = f.decimals ?? 2, z = d ? '.' + '0'.repeat(d) : '', s = sym.value.length > 1 ? `"${sym.value} "` : sym.value; set(k === 'Currency' ? { num: 'currency', symbol: sym.value, code: null } : { num: 'custom', code: `_-${s}* #,##0${z}_-;-${s}* #,##0${z}_-;_-${s}* "-"??_-;_-@_-`, symbol: sym.value }); } right.replaceChildren(places_(), field('Symbol', sym)); }
        else if (k === 'Custom') right.replaceChildren(field('Format code', h('input', { class: 'k-field code', value: f.code || '', spellcheck: 'false', oninput: e => e.target.value && set({ num: 'custom', code: e.target.value }) })), codes(k));
        else right.replaceChildren(codes(k));
      };
      const choose_ = k => { if (k === 'General') set({ num: 'general', code: null, decimals: null }); else if (k === 'Number') set({ num: 'number', code: null, decimals: f.decimals ?? 2 }); else if (k === 'Currency') set({ num: 'currency', code: null, decimals: f.decimals ?? 2 }); else if (k !== 'Custom' && CODES[k]) set({ num: 'custom', code: CODES[k][0] }); show(k); };
      const list = h('div', { class: 'pick', style: { height: '304px' } }, ['General', 'Number', 'Currency', 'Accounting', 'Date', 'Time', 'Percentage', 'Fraction', 'Scientific', 'Text', 'Custom'].map(k => h('button', { type: 'button', 'aria-selected': String(k === kind), onclick: e => { for (const b of list.children) b.ariaSelected = String(b === e.target); choose_(k); } }, k)));
      show(kind);
      return h('div', { class: 'two', style: { gridTemplateColumns: '160px 1fr' } }, list, h('div', { class: 'page', style: { minHeight: 0 } }, h('div', { class: 'k-label' }, h('span', {}, 'Sample'), sample), right));
    },
    Alignment: () => h('div', { class: 'two' }, field('Horizontal', pickOne([['', 'General'], ['left', 'Left'], ['center', 'Centre'], ['right', 'Right']], f.align || '', v => set({ align: v || null }))), field('Vertical', pickOne([['top', 'Top'], ['middle', 'Centre'], ['bottom', 'Bottom']], f.valign || 'bottom', v => set({ valign: v === 'bottom' ? null : v }))), field('Indent', h('input', { class: 'k-field', type: 'number', min: '0', max: '15', value: String(f.indent || 0), oninput: e => set({ indent: clamp(+e.target.value || 0, 0, 15) }) })), field('Direction, in degrees from -90 to 90', h('input', { class: 'k-field', type: 'number', min: '-90', max: '90', value: String(f.rotate === 255 ? 0 : f.rotate || 0), oninput: e => set({ rotate: clamp(Math.round(+e.target.value) || 0, -90, 90) }) })), tick('Wrap text', f.wrap, on => set({ wrap: on })), tick('Letters below each other', f.rotate === 255, on => set({ rotate: on ? 255 : 0 })), tick('Shrink to fit', f.shrink, on => set({ shrink: on })), tick('Merge cells', !!mergeAt(at.r, at.c), on => { mergeTo = on; })),
    Font: () => h('div', { class: 'page' }, h('div', { class: 'two' }, field('Font', pickOne([...new Set([f.font || 'Calibri', ...FONTS])].map(x => [x, x]), f.font || 'Calibri', v => set({ font: v === 'Calibri' ? null : v }))), field('Size', h('input', { class: 'k-field', type: 'number', min: '1', max: '409', value: String((f.size || 110) / 10), oninput: e => +e.target.value && set({ size: Math.round(clamp(+e.target.value, 1, 409) * 10) }) })), swatch('Colour', 'color', 'Automatic'), h('span'), tick('Bold', f.bold, on => set({ bold: on })), tick('Italic', f.italic, on => set({ italic: on })), field('Underline', pickOne([['', 'None'], ['1', 'Single'], ['2', 'Double']], f.underline ? f.double ? '2' : '1' : '', v => set({ underline: !!v, double: v === '2' }))), field('Position', pickOne([['0', 'Normal'], ['1', 'Superscript'], ['-1', 'Subscript']], f.script || 0, v => set({ script: +v }))), tick('Strikethrough', f.strike, on => set({ strike: on }))), h('div', { class: 'k-label' }, h('span', {}, 'Sample'), sample)),
    Border: () => { const bs = [['none', 'None'], ['outline', 'Outline'], ['inside', 'Inside'], ['all', 'All'], ['top', 'Top'], ['bottom', 'Bottom'], ['left', 'Left'], ['right', 'Right']].map(([k, label]) => h('button', { type: 'button', class: 'k-btn', onclick: e => { patch.border = k; for (const b of bs) b.classList.toggle('primary', b === e.target); } }, label)); const lc = h('button', { type: 'button', class: 'k-btn', onclick: () => Kit.colors(lc, { value: lineNow.color && '#' + lineNow.color, pick: c => { lineNow.color = hex(c); lc.textContent = c || 'Automatic'; } }) }, lineNow.color ? '#' + lineNow.color : 'Automatic'); return h('div', { class: 'page' }, h('div', { class: 'two' }, field('Line style', pickOne(Object.keys(CSS_LINE).map(k => [k, k[0].toUpperCase() + k.slice(1)]), lineNow.style, v => { lineNow.style = v; })), field('Line colour', lc)), h('div', { class: 'k-label' }, h('span', {}, 'Where'), h('div', { class: 'three', style: { gridTemplateColumns: 'repeat(4, 1fr)' } }, bs))); },
    Fill: () => h('div', { class: 'page' }, h('div', { class: 'two' }, swatch('Background colour', 'fill', 'No fill')), h('div', { class: 'k-label' }, h('span', {}, 'Sample'), sample)),
    Protection: () => h('div', { class: 'page' }, tick('Locked', !f.unlocked, on => set({ unlocked: !on })), tick('Hide the formula', f.veiled, on => set({ veiled: on })), h('p', { class: 'quiet-text' }, 'These count only while the sheet is protected, with Review, Protect sheet')),
  };
  let mergeTo = null, drawTimer;
  function draw() {
    Object.assign(sample.style, { fontWeight: f.bold ? 700 : 400, fontStyle: f.italic ? 'italic' : 'normal', textDecoration: [f.underline && 'underline', f.strike && 'line-through', f.underline && f.double && 'double'].filter(Boolean).join(' '), color: f.color ? '#' + f.color : '#1b1b1b', background: f.fill ? '#' + f.fill : '#fff', fontFamily: familyOf(f), fontSize: Math.min(28, (f.size || 110) / 7.5) + 'px' });
    clearTimeout(drawTimer);
    // The engine formats the sample, so it is exactly what the cell will show.
    drawTimer = setTimeout(async () => { if (raw === null) { sample.textContent = current.text || 'AaBbCc 123'; return; } const code = f.num === 'custom' ? f.code : { number: '#,##0', percent: '0', date: 'yyyy-mm-dd', currency: '#,##0' }[f.num] && (f.num === 'date' ? 'yyyy-mm-dd' : (f.num === 'currency' ? `"${f.symbol || '$'}"` : '') + (f.num === 'percent' ? '0' : '#,##0') + ((f.decimals ?? (f.num === 'percent' ? 0 : 2)) ? '.' + '0'.repeat(f.decimals ?? 2) : '') + (f.num === 'percent' ? '%' : '')); try { sample.textContent = code ? await invoke('try_formula', { sheet, r: at.r, c: at.c, input: `=TEXT(${raw.replace(/^=/, '')},"${code.replace(/"/g, '""')}")` }) : current.text; } catch { sample.textContent = current.text; } }, 60);
  }
  const body = h('div', {}), tabs = h('div', { class: 'dtabs', role: 'tablist' }, Object.keys(pages).map(k => h('button', { type: 'button', role: 'tab', onclick: () => open(k) }, k)));
  const open = k => { for (const b of tabs.children) b.ariaSelected = String(b.textContent === k); body.replaceChildren(h('div', { class: 'page' }, pages[k]())); draw(); };
  open(first);
  const ok = await dialog({ title: 'Format cells', wide: true, body: h('div', {}, tabs, body), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] });
  if (!ok) return;
  if (patch.border && patch.border !== 'none') patch.line = { ...lineNow };
  if (Object.keys(patch).length) await format(patch);
  if (mergeTo !== null) merge(mergeTo ? 'merge' : 'none');
}

// ---- Conditional formatting ----
const LOOKS = [['Light red fill with dark red text', { fill: 'FFC7CE', color: '9C0006' }], ['Yellow fill with dark yellow text', { fill: 'FFEB9C', color: '9C5700' }], ['Green fill with dark green text', { fill: 'C6EFCE', color: '006100' }], ['Light red fill', { fill: 'FFC7CE' }], ['Red text', { color: '9C0006' }], ['Bold', { bold: true }]];
const addCond = (rule, look, on = areas()) => task('cond', { index: null, cond: { areas: on, rule, look: look || {}, stop: false } });
async function condForm(title, fields, make) { const f = await form({ title, fields: [...fields, { id: 'look', label: 'Format with', type: 'select', options: LOOKS.map((l, i) => ({ value: i, label: l[0] })) }] }); if (f) addCond(make(f), LOOKS[+f.look][1]); }
const condMenu = () => {
  const val = { id: 'a', label: 'Value or formula' }, cell = (label, op, two_) => ({ label: label + '…', run: () => condForm(label, two_ ? [{ id: 'a', label: 'From' }, { id: 'b', label: 'To' }] : [val], f => ({ kind: 'cell', op, a: f.a, b: f.b || '' })) });
  const num = (label, more) => ({ label: label + '…', run: () => condForm(label, [{ id: 'n', label: more.percent ? 'Per cent' : 'How many', type: 'number', value: 10, min: 1, max: 1000 }], f => ({ kind: 'top', n: f.n || 10, percent: false, bottom: false, ...more })) });
  const swatches = (list, tile, fn) => ({ custom: h('div', { class: 'k-tiles', style: { '--cols': 3, padding: '4px' } }, list.map((x, i) => h('button', { class: 'k-tile', style: { width: '56px', height: '44px' }, 'aria-label': `Choice ${i + 1}`, onclick: () => { closePops(); focusGrid(); fn(x); } }, tile(x)))) });
  const tiles = (...all) => { const s = all.map(x => { x.custom.style.setProperty('--cols', 3); return x; }); return s; };
  return [
    { label: 'Highlight cells rules', items: [cell('Greater than', 'gt'), cell('Less than', 'lt'), cell('Between', 'between', true), cell('Equal to', 'eq'), { label: 'Text that contains…', run: () => condForm('Text that contains', [{ id: 'a', label: 'Text' }], f => ({ kind: 'text', op: 'contains', text: f.a })) }, { label: 'Duplicate values…', run: () => condForm('Duplicate values', [{ id: 'u', label: 'Highlight', type: 'select', options: [{ value: '', label: 'Duplicate' }, { value: '1', label: 'Unique' }] }], f => ({ kind: 'duplicate', unique: !!f.u })) }, { label: 'Blank cells…', run: () => condForm('Blank cells', [], () => ({ kind: 'blank', not: false })) }, { label: 'Errors…', run: () => condForm('Errors', [], () => ({ kind: 'error', not: false })) }] },
    { label: 'Top/bottom rules', items: [num('Top 10 items', {}), num('Top 10%', { percent: true }), num('Bottom 10 items', { bottom: true }), num('Bottom 10%', { percent: true, bottom: true }), { label: 'Above average…', run: () => condForm('Above average', [], () => ({ kind: 'average', below: false })) }, { label: 'Below average…', run: () => condForm('Below average', [], () => ({ kind: 'average', below: true })) }] }, '-',
    { label: 'Data bars', items: tiles(swatches(['A3205F', '2E75B6', '3A8F5C', 'E08A1E', 'C8463C', '7A5BB5'], c => h('span', { style: { display: 'grid', gap: '3px', width: '40px' } }, [36, 22, 30].map(w => h('i', { style: { width: w + 'px', height: '7px', background: '#' + c } }))), color => addCond({ kind: 'bars', color }))) },
    { label: 'Colour scales', items: tiles(swatches([['F8696B', 'FFEB84', '63BE7B'], ['63BE7B', 'FFEB84', 'F8696B'], ['FFFFFF', 'A3205F'], ['5A8AC6', 'FFFFFF', 'F8696B'], ['FFFFFF', '63BE7B'], ['FFEF9C', '63BE7B']], c => h('span', { style: { display: 'grid', width: '40px' } }, (c.length === 2 ? [c[1], Kit.mix('#' + c[0], '#' + c[1], .5).slice(1), c[0]] : [...c].reverse()).map(x => h('i', { style: { height: '10px', background: '#' + x } }))), colors => addCond({ kind: 'scale', colors }))) },
    { label: 'Icon sets', items: tiles(swatches(['arrows', 'lights', 'flags', 'signs', 'bars'], s => h('span', { style: { display: 'flex' } }, [2, 1, 0].map(l => iconMark([s, l]))), set => addCond({ kind: 'icons', set, reverse: false }))) }, '-',
    { label: 'New rule with a formula…', run: () => condForm('Format cells where this formula is true', [{ id: 'a', label: 'Formula, written for the first selected cell', placeholder: `=${name(selection().r0, selection().c0)}>10` }], f => ({ kind: 'formula', f: f.a.replace(/^=/, '') })) },
    { label: 'Clear rules', items: [{ label: 'From selected cells', run: () => task('clear_conds', { rect: selection() }) }, { label: 'From the whole sheet', run: () => task('clear_conds', { rect: null }) }] }, { label: 'Manage rules…', run: condManager },
  ];
};
function ruleText(r) {
  const ops = { gt: 'greater than', ge: 'at least', lt: 'less than', le: 'at most', eq: 'equal to', ne: 'not equal to', between: 'between', notbetween: 'not between' };
  return ({ cell: () => `Cell is ${ops[r.op]} ${r.a}${r.b ? ' and ' + r.b : ''}`, text: () => `Text ${{ contains: 'contains', notcontains: 'does not contain', begins: 'begins with', ends: 'ends with' }[r.op]} ${r.text}`, duplicate: () => r.unique ? 'Unique values' : 'Duplicate values', top: () => `${r.bottom ? 'Bottom' : 'Top'} ${r.n}${r.percent ? '%' : ''}`, average: () => `${r.below ? 'Below' : 'Above'} average`, blank: () => r.not ? 'Not blank' : 'Blank', error: () => r.not ? 'No error' : 'Error', formula: () => '=' + r.f, bars: () => 'Data bars', scale: () => 'Colour scale', icons: () => 'Icon set' }[r.kind] || (() => 'A rule from another program'))();
}
async function condManager() {
  const body = h('div', {}), draw = () => body.replaceChildren(info.conds.length ? h('table', { class: 'table' }, h('tr', {}, ['Rule', 'Look', 'Applies to', ''].map(x => h('th', {}, x))), info.conds.map((c, i) => h('tr', {}, h('td', {}, ruleText(c.rule)), h('td', {}, h('span', { class: 'styletile', style: { background: c.look?.fill ? '#' + c.look.fill : '#fff', color: '#' + (c.look?.color || '1b1b1b'), fontWeight: c.look?.bold ? 700 : 400 } }, 'AaBbCc')), h('td', {}, c.areas.map(rectName).join(', ')), h('td', { style: { whiteSpace: 'nowrap' } }, [['up', 'Move up', () => task('move_cond', { index: i, up: true }), !i], ['down', 'Move down', () => task('move_cond', { index: i, up: false }), i === info.conds.length - 1], ['delete', 'Delete rule', () => task('delete_cond', { index: i })]].map(([ic, label, fn, off]) => h('button', { type: 'button', class: 'k-cmd', 'aria-label': label, 'data-tip': label, disabled: !!off, onclick: () => fn().then(draw) }, icon(ic))))))) : h('p', {}, 'This sheet has no rules yet. Choose Conditional formatting on the Home tab to add one.'));
  draw(); await dialog({ title: 'Conditional formatting rules', wide: true, body, buttons: [{ label: 'Close', value: true, primary: true }] });
}

// ---- Data validation ----
async function checkDialog() {
  const old = about.check || { kind: 'any', op: 'between', a: '', b: '', blank: true, dropdown: true, style: 'stop', title: '', error: '', hint_title: '', hint: '' };
  const c = { ...old, areas: [] }, text = (k, label, ph) => field(label, h('input', { class: 'k-field', value: k === 'a' && c.kind === 'list' ? c.a.replace(/^"|"$/g, '') : c[k], placeholder: ph, oninput: e => { c[k] = e.target.value; } }));
  const mid = h('div', { class: 'page', style: { minHeight: '132px' } }), draw = () => mid.replaceChildren(...(c.kind === 'any' ? [] : c.kind === 'list' ? [text('a', 'Items, separated by commas, or a range such as =A1:A10'), tick('Show a drop-down in the cell', c.dropdown, on => { c.dropdown = on; })] : c.kind === 'custom' ? [text('a', 'Formula that must be true', `=${name(at.r, at.c)}<100`)] : [field('Condition', pickOne([['between', 'Between'], ['notbetween', 'Not between'], ['eq', 'Equal to'], ['ne', 'Not equal to'], ['gt', 'Greater than'], ['lt', 'Less than'], ['ge', 'At least'], ['le', 'At most']], c.op, v => { c.op = v; draw(); })), h('div', { class: 'two' }, text('a', c.op.includes('between') ? 'Minimum' : 'Value'), c.op.includes('between') && text('b', 'Maximum'))]));
  const body = h('div', { class: 'page' }, h('div', { class: 'two' }, field('Allow', pickOne([['any', 'Any value'], ['whole', 'Whole number'], ['decimal', 'Decimal'], ['list', 'List'], ['date', 'Date'], ['time', 'Time'], ['length', 'Text length'], ['custom', 'Formula']], c.kind, v => { c.kind = v; c.a = c.b = ''; draw(); })), tick('Ignore blank cells', c.blank, on => { c.blank = on; })), mid, h('div', { class: 'two' }, field('Hint title', h('input', { class: 'k-field', value: c.hint_title, oninput: e => { c.hint_title = e.target.value; } })), field('Hint shown when the cell is selected', h('input', { class: 'k-field', value: c.hint, oninput: e => { c.hint = e.target.value; } })), field('For wrong values', pickOne([['stop', 'Refuse them'], ['warning', 'Warn, but allow'], ['information', 'Inform only'], ['none', 'Say nothing']], c.style, v => { c.style = v; })), field('Message for wrong values', h('input', { class: 'k-field', value: c.error, oninput: e => { c.error = e.target.value; } }))));
  draw();
  const ok = await dialog({ title: 'Data validation', wide: true, body, buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Clear rule', value: 'clear' }, { label: 'Cancel', value: false }] });
  if (!ok) return;
  if (c.kind === 'list' && !c.a.startsWith('=')) c.a = `"${c.a.replace(/^"|"$/g, '').split(/[,;]/).map(x => x.trim()).filter(Boolean).join(',').replace(/"/g, '""')}"`; else if (c.kind !== 'any') { c.a = c.a.replace(/^=/, ''); c.b = c.b.replace(/^=/, ''); }
  if (ok !== 'clear' && c.kind !== 'any' && (!c.a || c.a === '""')) return toast('Nothing was changed, because no values were given for the rule', { error: true });
  every(rect => stepOf.task('check', { rect, check: ok === 'clear' || c.kind === 'any' && !c.hint ? null : c }));
}

// ---- Data tools ----
async function sortDialog() {
  let s, headings; try { [s, headings] = await sortWhat(); } catch (e) { return toast(String(e), { error: true }); }
  const col = at.c; if (s.r0 === s.r1) return toast('Select the list you want to sort first', { error: true });
  await selectRect(s);
  const cols = await headingNames(s), rowsBox = h('div', { class: 'page', style: { minHeight: '120px' } }), keys = [[clamp(col, s.c0, s.c1), true]], head = tick('My data has headings', headings, () => draw());
  const draw = () => rowsBox.replaceChildren(...keys.map((k, i) => h('div', { class: 'rowline' }, h('span', { style: { width: '56px' } }, i ? 'Then by' : 'Sort by'), pickOne(cols.map(c => ({ value: c.value, label: head.box.checked ? c.label : `Column ${colName(c.value)}` })), k[0], v => { k[0] = +v; }), pickOne([['1', 'A to Z, smallest first'], ['', 'Z to A, largest first']], k[1] ? '1' : '', v => { k[1] = !!v; }), h('button', { type: 'button', class: 'k-cmd', 'aria-label': 'Remove level', disabled: keys.length < 2, onclick: () => { keys.splice(i, 1); draw(); } }, icon('delete')))), h('div', {}, h('button', { type: 'button', class: 'k-btn', disabled: keys.length > 5, onclick: () => { keys.push([cols.find(c => !keys.some(k => k[0] === c.value))?.value ?? s.c0, true]); draw(); } }, icon('add'), 'Add level')));
  draw();
  if (await dialog({ title: 'Sort', wide: true, body: h('div', { class: 'page', style: { minHeight: 0 } }, head, rowsBox), buttons: [{ label: 'Sort', value: true, primary: true }, { label: 'Cancel', value: false }] })) task('sort_by', { rect: s, keys, headings: head.box.checked });
}
async function dedupeDialog() {
  const s = listArea();
  if (s.r0 === s.r1) return toast('Select the list to check first', { error: true });
  await selectRect(s);
  const cols = await headingNames(s), head = tick('My data has headings', hasHeadings(s)), ticks_ = cols.map(c => tick(c.label, true));
  if (await dialog({ title: 'Remove duplicates', body: h('div', { class: 'page', style: { minHeight: 0 } }, h('p', {}, 'Rows that are the same in all these columns are removed, except the first'), head, h('div', { class: 'pick', style: { height: '200px', padding: '4px 12px' } }, ticks_)), buttons: [{ label: 'Remove', value: true, primary: true }, { label: 'Cancel', value: false }] })) task('dedupe', { rect: s, cols: cols.filter((c, i) => ticks_[i].box.checked).map(c => c.value), headings: head.box.checked });
}
async function splitDialog() {
  const s = selection();
  if (s.c0 !== s.c1) return toast('Select cells in one column to split', { error: true });
  const f = await form({ title: 'Text to columns', intro: 'Splits each text at a separator and puts the parts in the columns to the right, over what is there', fields: [{ id: 'by', label: 'Separator', type: 'select', options: [{ value: ',', label: 'Comma' }, { value: ';', label: 'Semicolon' }, { value: ' ', label: 'Space' }, { value: '\t', label: 'Tab' }, { value: 'x', label: 'Other' }, { value: 'fixed', label: 'Fixed width' }] }, { id: 'other', label: 'Other separator' }, { id: 'merge', label: 'Treat several separators in a row as one', type: 'check' }], ok: 'Split' });
  if (!f) return;
  const rect = { ...s, r1: Math.min(s.r1, info.used[0]) };
  if (f.by === 'fixed') { const cuts = await cutsDialog(rect); return cuts?.length && task('split', { rect, by: '', merge: false, cuts }); }
  const by = f.by === 'x' ? f.other : f.by; if (by) task('split', { rect, by, merge: f.merge });
}
/** Lets the places be clicked where each text is cut. */
async function cutsDialog(rect) {
  const view = await invoke('get_view', { sheet, rects: [{ ...rect, r1: Math.min(rect.r1, rect.r0 + 9) }] }), lines = view.cells.map(c => c.input).filter(Boolean), n = Math.min(120, Math.max(2, ...lines.map(l => l.length))), cuts = new Set();
  const box = h('div', { class: 'cuts' }), draw = () => { for (const b of box.querySelectorAll('button')) b.ariaPressed = String(cuts.has(+b.dataset.at)); };
  box.append(h('div', { class: 'ruler' }, Array.from({ length: n - 1 }, (_, i) => h('button', { type: 'button', 'aria-label': `Cut after ${i + 1} ${i ? 'letters' : 'letter'}`, 'aria-pressed': 'false', 'data-at': String(i + 1), onclick: () => { cuts.delete(i + 1) || cuts.add(i + 1); draw(); } }))), ...lines.map(l => h('pre', {}, l.slice(0, 120))));
  return await dialog({ title: 'Text to columns', wide: true, body: h('div', { class: 'page', style: { minHeight: 0 } }, h('p', {}, 'Click where each column should end. Click a line again to take it away.'), box), buttons: [{ label: 'Split', value: true, primary: true }, { label: 'Cancel', value: false }] }) ? [...cuts].sort((a, b) => a - b) : null;
}
async function advancedDialog() {
  const s = listArea();
  if (s.r0 === s.r1) return toast('Select a list with headings first', { error: true });
  const f = await form({ title: 'Advanced filter', intro: 'The criteria are cells with some of the list’s headings and, below them, conditions such as >100 or Ann. Conditions in one row hold together; each further row is another choice.', fields: [{ id: 'at', label: 'List', value: rectName(s) }, { id: 'crit', label: 'Criteria', placeholder: 'H1:I3' }, { id: 'to', label: 'Copy the rows to, or empty to hide the others here', placeholder: 'K1' }, { id: 'unique', label: 'Unique rows only', type: 'check' }], ok: 'Filter' }), rect = f && rangeFrom(f.at);
  if (rect) task('advanced_filter', { rect, criteria: f.crit, to: f.to.trim() || null, unique: f.unique });
}
/** Names cells after the headings beside them. */
async function namesFrom() {
  const s = selection();
  if (s.r0 === s.r1 && s.c0 === s.c1) return toast('Select the cells together with their headings first', { error: true });
  const f = await form({ title: 'Create names from selection', intro: 'The names are taken from the headings in', fields: [{ id: 'top', label: 'Top row', type: 'check', value: s.r1 > s.r0 }, { id: 'side', label: 'Left column', type: 'check', value: s.r1 === s.r0 || s.c0 < s.c1 && cells.get(key(s.r1, s.c0))?.kind === 'text' }] });
  if (!f) return;
  const v = await invoke('get_view', { sheet, rects: [{ ...s, r1: s.r0 }, { ...s, c1: s.c0, r1: Math.min(s.r1, info.used[0]) }] }), steps = [], done = new Set();
  const add = (cell, rect) => { const word = cell.text.trim().replace(/[^\p{L}\p{N}_.]+/gu, '_').replace(/^(?=\d)/, '_').replace(/^([A-Za-z]{1,3}\d+)$/, '$1_'); if (!word || done.has(word.toLowerCase())) return; done.add(word.toLowerCase()); steps.push(stepOf.task('set_name', { old: names.find(n => n.name.toLowerCase() === word.toLowerCase())?.name || null, name: word, refers: '=' + quoted(sheets[sheet]) + absName(rect) })); };
  for (const x of v.cells) { if (f.top && x.r === s.r0 && !(f.side && x.c === s.c0)) add(x, { ...s, r0: s.r0 + 1, c0: x.c, c1: x.c }); else if (f.side && x.c === s.c0 && !(f.top && x.r === s.r0)) add(x, { ...s, c0: s.c0 + 1, r0: x.r, r1: x.r }); }
  if (!steps.length) return toast('No headings were found to make names from', { error: true });
  const r = await change('several', { sheet, steps });
  if (r.ok) toast(`Named ${plural(steps.length, 'range')}`);
}
const SYMBOLS = ['€£¥¢$₽₺₴©®™§¶°ªº', '±×÷≈≠≤≥∞√∑∏∫∂∆µπΩ', '←↑→↓↔↕⇒⇐✓✔✗✘•◦‣', '½⅓¼¾⅔⅛¹²³⁴ⁿ₁₂₃', '–—…‘’“”„«»‹›¿¡', 'ăâîșțĂÂÎȘȚáéíóúàèùäöüßñçøåæœ', 'αβγδεθλμσφψωΓΔΘΛΣΦΨ', '■□▲△▼▽◆◇○●★☆♠♣♥♦'];
function symbolDialog() {
  const was = editing;
  dialog({ title: 'Symbol', wide: true, body: h('div', { class: 'symbols' }, SYMBOLS.map(l => h('div', {}, [...l].map(ch => h('button', { type: 'button', 'aria-label': ch, onclick: e => e.currentTarget.closest('form').end(ch) }, ch))))), buttons: [{ label: 'Cancel', value: null }] }).then(ch => {
    if (!ch || was && editing !== was) return;
    if (!editing && !begin(current.input)) return;
    const box = activeBox() === bar ? bar : edit; box.focus({ preventScroll: true }); if (!was) box.setSelectionRange(box.value.length, box.value.length); box.setRangeText(ch, box.selectionStart, box.selectionEnd, 'end'); typed(box);
  });
}
async function goalDialog() {
  const f = await form({ title: 'Goal seek', intro: 'Finds the number one cell needs so that a formula gives the result you want', fields: [{ id: 'cell', label: 'Cell with the formula', value: name(at.r, at.c) }, { id: 'value', label: 'Should become', type: 'number' }, { id: 'by', label: 'By changing this cell' }], ok: 'Find' });
  if (!f || f.value === null) return;
  const a = rangeFrom(f.cell), b = a && rangeFrom(f.by);
  if (b) task('goal', { r: a.r0, c: a.c0, value: f.value, by_r: b.r0, by_c: b.c0 });
}

// ---- Functions and names ----
function putInFormula(text, back = 0) {
  if (!editing) { if (!begin('=')) return; editing.typed = true; }
  const box = activeBox() === bar ? bar : edit, a = editing.point ? editing.point.start : box.selectionStart, z = editing.point ? editing.point.end : box.selectionEnd, v = box.value.startsWith('=') ? box.value : '=' + box.value, add = v.length - box.value.length;
  edit.value = bar.value = v.slice(0, Math.max(1, a + add)) + text + v.slice(Math.max(1, z + add));
  const p = Math.max(1, a + add) + text.length - back;
  editing.point = null; box.focus({ preventScroll: true }); box.setSelectionRange(p, p); fit(); drawRefs(); suggest(box);
}
const insertFunction = n => putInFormula(FUNCTIONS[n].args === '()' ? n + '()' : n + '()', FUNCTIONS[n].args === '()' ? 0 : 1);
const pasteName = () => names.length ? menu(edit, names.map(n => ({ label: n.name, run: () => putInFormula(n.name) }))) : toast('No names are defined yet');
async function functionDialog() {
  const was = editing;
  let cat = '', chosen_ = 'SUM';
  const list = h('div', { class: 'pick', role: 'listbox' }), about_ = h('div', { style: { minHeight: '68px' } }), box = h('input', { class: 'k-field', placeholder: 'Search, for example “average” or “round”', 'aria-label': 'Search for a function', oninput: () => draw() });
  const draw = () => {
    const t = box.value.trim().toLowerCase(), all = Object.entries(FUNCTIONS).filter(([n, f]) => (!cat || f.category === cat) && (!t || n.toLowerCase().includes(t) || f.text.toLowerCase().includes(t))).sort((a, b) => (t ? b[0].toLowerCase().startsWith(t) - a[0].toLowerCase().startsWith(t) : 0) || (a[0] < b[0] ? -1 : 1));
    if (!all.some(a => a[0] === chosen_)) chosen_ = all[0]?.[0];
    list.replaceChildren(...all.map(([n]) => h('button', { type: 'button', role: 'option', 'aria-selected': String(n === chosen_), onclick: () => { chosen_ = n; mark(); }, ondblclick: () => list.closest('form').requestSubmit() }, n)));
    mark();
  };
  const mark = () => { for (const b of list.children) b.ariaSelected = String(b.textContent === chosen_); const f = FUNCTIONS[chosen_]; about_.replaceChildren(...(f ? [h('b', { style: { fontWeight: 600 } }, chosen_ + f.args), h('p', {}, f.text)] : [h('p', {}, 'No function matches. Try another word.')])); };
  box.addEventListener('keydown', e => { if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); const l = [...list.children], i = l.findIndex(b => b.textContent === chosen_) + (e.key === 'ArrowDown' ? 1 : -1); if (l[i]) { chosen_ = l[i].textContent; mark(); l[i].scrollIntoView({ block: 'nearest' }); } } });
  draw();
  const ok = await dialog({ title: 'Insert function', body: h('div', { class: 'page', style: { minHeight: 0 } }, box, field('Category', pickOne([['', 'All'], ...CATEGORIES.map(c => [c, c])], '', v => { cat = v; draw(); })), list, about_), buttons: [{ label: 'Insert', value: true, primary: true }, { label: 'Cancel', value: false }] });
  if (ok && chosen_ && (!was || editing === was)) insertFunction(chosen_);
}
async function nameDialog(old) {
  const f = await form({ title: old ? 'Edit name' : 'Define name', intro: 'Use a name in formulas instead of cell letters and numbers, such as =Price*Quantity', fields: [{ id: 'name', label: 'Name', value: old?.name || (current.kind === 'text' ? current.text.trim().replace(/[^\p{L}\w.]+/gu, '_') : '') }, { id: 'refers', label: 'Refers to', value: old?.refers || '=' + quoted(sheets[sheet]) + absName(selection()) }] });
  if (f) await task('set_name', { old: old?.name || null, name: f.name.trim(), refers: f.refers.startsWith('=') ? f.refers : '=' + f.refers });
}
async function nameManager() {
  names = await invoke('names');
  const go = await dialog({ title: 'Name manager', wide: true, body: names.length ? h('table', { class: 'table' }, h('tr', {}, ['Name', 'Value', 'Refers to', ''].map(x => h('th', {}, x))), names.map(n => h('tr', {}, h('td', {}, n.name), h('td', {}, n.value), h('td', {}, n.refers), h('td', { style: { whiteSpace: 'nowrap' } }, h('button', { type: 'button', class: 'k-cmd', 'aria-label': `Edit ${n.name}`, onclick: e => e.target.closest('form').end({ edit: n }) }, icon('edit')), h('button', { type: 'button', class: 'k-cmd', 'aria-label': `Delete ${n.name}`, onclick: e => e.target.closest('form').end({ remove: n }) }, icon('delete')))))) : h('p', {}, 'No names yet. A name stands for a cell, a range or a value, and makes formulas easier to read.'), buttons: [{ label: 'New name', value: 'new' }, { label: 'Close', value: null, primary: true }] });
  if (go === 'new') await nameDialog(); else if (go?.edit) await nameDialog(go.edit); else if (go?.remove) await task('delete_name', { name: go.remove.name }); else return;
  return nameManager();
}
function explainCell() {
  const f = current.input.startsWith('=') ? refsIn(current.input, sheet) : [], kind = { number: 'a number', text: 'text', bool: 'TRUE or FALSE', error: 'an error', empty: 'nothing' }[current.kind] || 'a value';
  dialog({ title: `Cell ${name(at.r, at.c)}`, body: h('div', { class: 'page', style: { minHeight: 0 } }, h('p', {}, `Shows ${kind}${current.text ? `: ${current.text}` : ''}`), current.input.startsWith('=') && h('p', {}, `Formula: ${current.input}`), f.length > 0 && h('p', {}, `Uses ${[...new Set(f.map(x => (x.on !== sheet ? quoted(sheets[x.on] || '?') : '') + rectName(x.s)))].join(', ')}`), about.explain && h('p', {}, about.explain), about.array && h('p', {}, `Its result fills ${rectName(about.array)}`), about.spilled && h('p', {}, `Filled by the formula in ${name(...about.spilled)}`)) });
}

// ---- Cells ----

async function pasteDialog() {
  const f = await form({ title: 'Paste special', fields: [{ id: 'what', label: 'Paste', type: 'select', options: [{ value: 'all', label: 'All' }, { value: 'formulas', label: 'Formulas' }, { value: 'values', label: 'Values' }, { value: 'numbers', label: 'Values and number formats' }, { value: 'formats', label: 'Formats' }, { value: 'plain', label: 'All but borders' }, { value: 'widths', label: 'Column widths' }] }, { id: 'op', label: 'Combine with what is there', type: 'select', options: [{ value: '', label: 'No' }, { value: 'add', label: 'Add' }, { value: 'sub', label: 'Subtract' }, { value: 'mul', label: 'Multiply' }, { value: 'div', label: 'Divide' }] }, { id: 'skip', label: 'Skip blank cells', type: 'check' }, { id: 'transpose', label: 'Transpose: turn rows into columns', type: 'check' }], ok: 'Paste' });
  if (f) pasteButton(f);
}
async function linkDialog() {
  const f = await form({ title: 'Link', fields: [{ id: 'text', label: 'Text to show', value: current.text }, { id: 'to', label: 'Address, or a cell such as #Sheet1!A1', value: about.link || '', placeholder: 'https://' }] });
  if (!f || !f.to.trim()) return;
  let to = f.to.trim();
  if (!/^(https?:|mailto:|#)/i.test(to)) to = /^[^\s@]+@[^\s@]+$/.test(to) ? 'mailto:' + to : /^[a-z][a-z\d+.-]*:/i.test(to) ? to : 'https://' + to;
  task('link', { r: at.r, c: at.c, to, text: f.text !== current.text || !current.text ? f.text || to : null });
}
async function noteDialog() { const f = await form({ title: about.note ? 'Edit note' : 'New note', fields: [{ id: 't', label: `Note on ${name(at.r, at.c)}`, type: 'textarea', value: about.note || '' }], ok: 'Save' }); if (f) task('note', { r: at.r, c: at.c, text: f.t.trim() || null }); }
async function headerDialog() {
  const parts = x => { const o = { L: '', C: '', R: '' }; let k = 'C'; for (const t of (x || '').split(/(&[LCR])/)) if (/^&[LCR]$/.test(t)) k = t[1]; else o[k] += t; return o; }, a = parts(info.page.header), b = parts(info.page.footer), one = (o, k, label) => field(label, h('input', { class: 'k-field', value: o[k], oninput: e => { o[k] = e.target.value; } }));
  const ok = await dialog({ title: 'Header and footer', wide: true, body: h('div', { class: 'page', style: { minHeight: 0 } }, h('p', { class: 'quiet-text' }, 'Shown on printed pages. &P is the page number, &N the number of pages, &D the date, &A the sheet and &F the file.'), h('div', { class: 'three' }, one(a, 'L', 'Header left'), one(a, 'C', 'Header centre'), one(a, 'R', 'Header right'), one(b, 'L', 'Footer left'), one(b, 'C', 'Footer centre'), one(b, 'R', 'Footer right'))), buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] });
  const text = o => ['L', 'C', 'R'].filter(k => o[k]).map(k => '&' + k + o[k]).join('');
  if (ok) pageSet({ header: text(a), footer: text(b) });
}

// ---- Charts ----
async function chartTitle() { const i = chosen.chart, f = await form({ title: 'Chart title', fields: [{ id: 't', label: 'Title', value: chosenChart().title }] }); if (f) saveChart(i, { title: f.t }); }
async function axisTitles() { const i = chosen.chart, c = chosenChart(), f = await form({ title: 'Axis titles', fields: [{ id: 'x', label: 'Horizontal axis', value: c.x_title }, { id: 'y', label: 'Vertical axis', value: c.y_title }, c.parts.some(p => p.second) && { id: 'y2', label: 'Secondary vertical axis', value: c.y2_title }].filter(Boolean) }); if (f) saveChart(i, { x_title: f.x, y_title: f.y, y2_title: f.y2 ?? '' }); }
/** Lets each series be columns, a line or an area, on the left or the right axis. */
async function seriesType() {
  const i = chosen.chart, { chart: c, data } = info.charts[i], count = Math.max(...data.series.map(s => s.at)) + 1, same = ['column', 'line', 'area'].includes(c.kind);
  const parts = Array.from({ length: count }, (_, k) => ({ ...(c.parts[k] || (same ? { kind: c.kind, stacked: c.stacked, second: false } : { kind: k < Math.ceil(count / 2) ? 'column' : 'line', stacked: false, second: false })) }));
  const types = [['column', 'Clustered column'], ['column+', 'Stacked column'], ['line', 'Line'], ['line+', 'Stacked line'], ['area', 'Area'], ['area+', 'Stacked area']], list = h('div', { class: 'serieslist' });
  const picks = [];
  list.replaceChildren(h('b', {}, 'Series'), h('b', {}, 'Chart type'), h('b', {}, 'Secondary axis'), ...data.series.flatMap(({ name, at }) => {
    const p = parts[at], look = () => p.kind + (p.stacked ? '+' : ''), type = pickOne(types, look(), v => set({ kind: v.replace('+', ''), stacked: v.endsWith('+') })), second = h('input', { type: 'checkbox', 'aria-label': `Secondary axis for ${name}`, checked: p.second, onchange: () => set({ second: second.checked }) });
    // Series of one kind on one axis are stacked together or not at all.
    const set = x => { Object.assign(p, x); for (const q of parts) if (q.kind === p.kind && q.second === p.second) q.stacked = p.stacked; for (const f of picks) f(); };
    picks.push(() => { type.value = look(); });
    type.setAttribute('aria-label', `Chart type for ${name}`);
    return [h('span', {}, name), type, h('label', { class: 'k-check' }, second)];
  }));
  if (await dialog({ title: 'Chart type of each series', body: list, buttons: [{ label: 'OK', value: true, primary: true }, { label: 'Cancel', value: false }] })) saveChart(i, { kind: 'combo', parts });
}
async function chartData() { const i = chosen.chart, f = await form({ title: 'Select data', fields: [{ id: 'at', label: 'Cells to draw, with their headings', value: rectName(chosenChart().data) }] }), s = f && rangeFrom(f.at); if (s) saveChart(i, { data: s }); }
