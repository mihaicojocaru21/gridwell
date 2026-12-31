// The setup and the uninstaller: what they ask, what they are doing and how it went.
'use strict';
(async () => {
const { h, invoke } = Kit, $ = id => document.getElementById(id), and = l => l.length < 2 ? l.join('') : l.slice(0, -1).join(', ') + ' and ' + l.at(-1);
if (location.search.includes('mica')) document.documentElement.classList.add('mica');
const { mode, folder, apps } = await invoke('begin'), removing = mode === 'remove';
const ASK = {
  install: { head: 'Install the apps', intro: 'They open and save Excel, Word and PowerPoint files', go: 'Install', busy: 'Installing', tick: 'Add shortcuts to the desktop', note: `They go to ${folder}. Your default apps stay as they are.` },
  update: { head: 'Update the apps', intro: 'Your files and settings stay as they are', go: 'Update', busy: 'Updating', tick: 'Add shortcuts to the desktop', note: `They are in ${folder}` },
  remove: { head: 'Remove the apps', intro: 'Your documents, workbooks and presentations stay where they are', go: 'Remove', busy: 'Removing', tick: 'Also delete settings, recent files and recovery copies of unsaved work', note: '' }
}[mode];
const say = (text, kind = '') => { $('note').textContent = text; $('note').className = kind; };
const rows = apps.map(([name, about], i) => h('li', {}, h('img', { src: ['sheets', 'docs', 'slides'][i] + '.png', alt: '' }), h('div', {}, h('b', {}, name), h('span', {}, about))));
$('apps').append(...rows);
$('head').textContent = ASK.head; $('intro').textContent = ASK.intro; $('ticktext').textContent = ASK.tick; $('go').textContent = ASK.go; $('leave').textContent = 'Cancel'; say(ASK.note);

const working = on => { for (const id of ['go', 'leave', 'tick']) $(id).disabled = on; if (on) $('go').textContent = ASK.busy; };
function done(left) {
  $('choice').hidden = $('go').hidden = true; $('leave').textContent = 'Close'; $('leave').disabled = false;
  $('head').textContent = `The apps are ${{ install: 'installed', update: 'updated', remove: 'removed' }[mode]}`;
  if (removing) { rows.forEach(r => r.classList.add('gone')); $('intro').textContent = 'Your documents, workbooks and presentations are where they were'; say(left.length ? `The settings of ${and(left)} could not be deleted` : '', 'warn'); $('leave').focus(); return; }
  $('intro').textContent = 'You find them in Start'; say('To open a file with one of them, right-click it and choose Open with');
  rows.forEach((r, i) => r.append(h('button', { class: 'k-btn', 'aria-label': `Open ${apps[i][0]}`, onclick: () => invoke('open_app', { index: i }).catch(e => say(e, 'bad')) }, 'Open')));
  rows[0].querySelector('button').focus();
}
$('go').onclick = async () => {
  working(true); say('');
  try {
    const r = await invoke('go', { tick: $('tick').checked });
    if (!r.open.length) return done(r.left);
    say(`${and(r.open)} ${r.open.length > 1 ? 'are' : 'is'} open. Save your work there and close ${r.open.length > 1 ? 'them' : 'it'}, then try again`, 'warn'); working(false); $('go').textContent = 'Try again';
  } catch (e) { say(String(e), 'bad'); working(false); $('go').textContent = 'Try again'; }
  $('go').focus();
};
$('leave').onclick = () => invoke('leave');
addEventListener('keydown', e => { if (e.key === 'Escape' && !$('leave').disabled) invoke('leave'); });
addEventListener('contextmenu', e => e.preventDefault());
$('go').focus();
})();
