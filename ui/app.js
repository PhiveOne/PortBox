'use strict';
// PortBox: a tab per machine (its ports, title screens to click), each game's drawer (details and own settings) and the
// global settings that win over every game's own (see src/main.rs for how they are applied at launch).

const TAURI = window.__TAURI__;
const $ = (sel, el = document) => el.querySelector(sel);
const h = (tag, attrs = {}, ...kids) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'html') e.innerHTML = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  for (const kid of kids.flat()) if (kid !== null && kid !== undefined && kid !== false) e.append(kid.nodeType ? kid : document.createTextNode(kid));
  return e;
};
const svg = path => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.innerHTML = `<path d="${path}"/>`; return s; };
const ICON = {
  play: 'M8 5v14l11-7z',
  star: 'M12 17.27L18.18 21l-1.64-7.03L22 9.24l-7.19-.61L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21z',
  starOutline: 'M22 9.24l-7.19-.62L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21 12 17.27 18.18 21l-1.63-7.03L22 9.24zM12 15.4l-3.76 2.27 1-4.28-3.32-2.88 4.38-.38L12 6.1l1.71 4.04 4.38.38-3.32 2.88 1 4.28L12 15.4z',
  gear: 'M19.14 12.94a7.07 7.07 0 0 0 0-1.88l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.49.49 0 0 0-.59-.22l-2.39.96a7 7 0 0 0-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84a.48.48 0 0 0-.47.41l-.36 2.54a7.4 7.4 0 0 0-1.62.94l-2.39-.96a.48.48 0 0 0-.59.22L2.74 8.87a.47.47 0 0 0 .12.61l2.03 1.58a7.3 7.3 0 0 0 0 1.88l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54a7.4 7.4 0 0 0 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32a.47.47 0 0 0-.12-.61l-2.01-1.58zM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2z',
  reset: 'M12 5V1L7 6l5 5V7a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z',
  up: 'M7.41 15.41L12 10.83l4.59 4.58L18 14l-6-6-6 6z',
  down: 'M7.41 8.59L12 13.17l4.59-4.58L18 10l-6 6-6-6z',
  close: 'M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z',
};

// ------------------------------------------------------------------------------------------------ themes
// PortBox's own colours, and the five palettes of SuperWonders' overlay (SuperWonders-1.2.0, runtime/src/overlay/
// overlay_ui.cpp kThemes, MIT; values copied as they are there). Each gives accent, accent2, text, text_dim, text_off,
// panel, card, back_top, back_mid; the rest of PortBox's surfaces are mixed from those.
const THEMES = [
  { name: 'PortBox', note: 'Green on graphite', fixed: true },
  { name: 'Obsidian', accent: [244, 91, 147], accent2: [122, 200, 255], text: [244, 246, 250], text_dim: [174, 180, 194], text_off: [106, 112, 128],
    panel: [18, 20, 26], card: [25, 28, 36], back_top: [11, 13, 18], back_mid: [18, 21, 29] },
  { name: 'Cobalt', accent: [79, 158, 255], accent2: [130, 217, 255], text: [244, 247, 252], text_dim: [172, 184, 204], text_off: [104, 116, 138],
    panel: [15, 20, 29], card: [22, 29, 42], back_top: [10, 14, 21], back_mid: [16, 23, 35] },
  { name: 'Emerald', accent: [52, 211, 153], accent2: [124, 236, 196], text: [243, 248, 246], text_dim: [170, 188, 180], text_off: [102, 120, 112],
    panel: [16, 22, 20], card: [22, 32, 28], back_top: [10, 15, 13], back_mid: [16, 25, 21] },
  { name: 'Amber', accent: [245, 158, 11], accent2: [252, 211, 77], text: [248, 246, 242], text_dim: [188, 180, 168], text_off: [120, 114, 104],
    panel: [21, 19, 17], card: [30, 27, 23], back_top: [14, 12, 10], back_mid: [23, 20, 16] },
  { name: 'Crimson', accent: [239, 68, 68], accent2: [252, 165, 165], text: [246, 246, 248], text_dim: [180, 180, 188], text_off: [112, 112, 120],
    panel: [18, 18, 21], card: [26, 26, 32], back_top: [11, 11, 14], back_mid: [20, 18, 22] },
  { name: 'Gold', accent: [250, 204, 21], accent2: [254, 240, 138], text: [248, 247, 240], text_dim: [190, 187, 170], text_off: [122, 118, 102],
    panel: [23, 22, 15], card: [32, 31, 21], back_top: [15, 15, 10], back_mid: [24, 23, 15] },
  { name: 'Silver', accent: [203, 213, 225], accent2: [241, 245, 249], text: [245, 246, 248], text_dim: [181, 187, 197], text_off: [118, 124, 136],
    panel: [24, 25, 28], card: [33, 34, 38], back_top: [15, 16, 18], back_mid: [20, 21, 24] },
];
const rgb = c => `rgb(${c.map(Math.round).join(', ')})`;
const mixc = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
// The CSS variables of style.css :root for a theme (PortBox's own: none, the stylesheet's values stand).
function themeVars(t) {
  if (t.fixed) return {};
  const lift = k => rgb(mixc(t.panel, t.text, k));
  return {
    '--bg': rgb(t.back_mid), '--bg-rgb': t.back_mid.join(', '), '--bg-2': rgb(mixc(t.back_mid, t.panel, .5)),
    '--panel': rgb(t.card), '--panel-2': lift(.07), '--line': lift(.1),
    '--bar-top': rgb(mixc(t.card, t.text, .02)), '--bar-bottom': rgb(t.panel), '--deep': rgb(t.back_top), '--field': rgb(t.back_top),
    '--raise-1': lift(.05), '--raise-2': lift(.08), '--raise-3': lift(.12), '--raise-3b': lift(.15), '--raise-4': lift(.22),
    '--text': rgb(t.text), '--text-2': rgb(t.text_dim), '--text-3': rgb(t.text_off),
    '--accent': rgb(t.accent), '--accent-rgb': t.accent.join(', '), '--accent-2': rgb(t.accent2),
  };
}
const ALL_THEME_VARS = Object.keys(themeVars(THEMES[1]));
function applyTheme(name) {
  const t = THEMES.find(x => x.name.toLowerCase() === String(name || '').toLowerCase()) || THEMES[0];
  const root = document.documentElement.style;
  for (const k of ALL_THEME_VARS) root.removeProperty(k);
  for (const [k, v] of Object.entries(themeVars(t))) root.setProperty(k, v);
  localStorage.setItem('portbox.theme', t.name); // shown at once next start, before the library loads
  return t.name;
}
applyTheme(localStorage.getItem('portbox.theme'));

// ------------------------------------------------------------------------------------------------ backend
async function api(cmd, args = {}) {
  if (TAURI) return TAURI.core.invoke(cmd, args);
  return mockApi(cmd, args);
}
function titleUrl(g) {
  if (!g || !g.image) return null;
  if (!TAURI) return g.image;
  return 'http://title.localhost/' + g.image;
}

// ------------------------------------------------------------------------------------------------ state
const prefs = Object.assign({ tile: 280, view: null, lib: {} }, JSON.parse(localStorage.getItem('portbox.prefs') || '{}'));
const savePrefs = () => localStorage.setItem('portbox.prefs', JSON.stringify(prefs));
// Which settings cards are folded shut: kept in prefs and written to data\portbox.json, like theme and tab order.
const saveFolded = () => { savePrefs(); api('set_folded', { sections: prefs.folded || [] }).catch(() => {}); };
const libPrefs = () => (prefs.lib[prefs.view] ||= { groupBy: 'genre', sortBy: 'title', favOnly: false });
let library = { machines: [], folders: [], added: [], games: [], data_dir: '' };
let globalCfg = {};
let visibleTiles = [];
let focusIdx = -1;
let drawerGame = null;
let drawerCfg = {};
let drawerCat = 'display';
let capturing = null;

function toast(msg, err = false) {
  const t = $('#toast');
  t.textContent = msg;
  t.className = 'toast show' + (err ? ' err' : '');
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => (t.className = 'toast' + (err ? ' err' : '')), err ? 5500 : 3000);
}
const shownMachines = () => library.machines.filter(m => !m.hidden);
const machineName = id => (library.machines.find(m => m.id === id) || {}).name || id;
const isMachineView = () => prefs.view && prefs.view !== 'settings';

// ------------------------------------------------------------------------------------------------ tabs
function renderTabs() {
  const nav = $('#tabs');
  const tabs = shownMachines().map(m => h('button', { class: 'tab', 'data-view': m.id, title: m.boards.map(b => b[1]).join(', '),
    onclick: () => { $('#search').value = ''; showView(m.id); } }, m.name, h('span', { class: 'n' }, String(m.count))));
  tabs.push(h('button', { class: 'tab settings-tab', 'data-view': 'settings', onclick: () => showView('settings') }, 'Settings'));
  nav.replaceChildren(...tabs);
  for (const t of nav.children) t.classList.toggle('active', t.dataset.view === prefs.view);
  for (const t of tabs.slice(0, -1)) t.addEventListener('pointerdown', e => dragTab(e, t));
}

// Drag a machine tab sideways to move it; the new order is saved as tab_order in data\portbox.json. Pointer events, not
// HTML drag and drop, which WebView2 does not deliver while the window takes dropped files.
function dragTab(e, tab) {
  if (e.button !== 0) return;
  const nav = $('#tabs');
  const startX = e.clientX;
  let dragging = false;
  const others = () => [...nav.querySelectorAll('.tab:not(.settings-tab)')].filter(t => t !== tab);
  const move = ev => {
    const dx = ev.clientX - startX;
    if (!dragging) {
      if (Math.abs(dx) < 6) return;
      dragging = true;
      tab.classList.add('dragging');
      nav.classList.add('reordering');
    }
    // Put the tab before the first other tab whose middle is right of the pointer, then let it follow the pointer.
    tab.style.transform = '';
    const before = others().find(t => { const r = t.getBoundingClientRect(); return ev.clientX < r.left + r.width / 2; });
    const anchor = before || nav.querySelector('.settings-tab');
    if (tab.nextElementSibling !== anchor) nav.insertBefore(tab, anchor);
    const r = tab.getBoundingClientRect();
    tab.style.transform = `translateX(${ev.clientX - (r.left + r.width / 2)}px)`;
  };
  const up = async () => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    window.removeEventListener('pointercancel', up);
    if (!dragging) return;
    tab.style.transform = '';
    tab.classList.remove('dragging');
    nav.classList.remove('reordering');
    // The click that ends a drag does not open the tab.
    tab.addEventListener('click', ev => { ev.stopImmediatePropagation(); ev.preventDefault(); }, { capture: true, once: true });
    const shown = [...nav.querySelectorAll('.tab:not(.settings-tab)')].map(t => t.dataset.view);
    // Hidden machines keep their places; the shown ones take the dragged order.
    let i = 0;
    const order = library.machines.map(m => m.hidden ? m.id : shown[i++]);
    const hidden = library.machines.filter(m => m.hidden).map(m => m.id);
    if (order.join() === library.machines.map(m => m.id).join()) return;
    try { await api('set_tabs', { order, hidden }); await loadLibrary(); if (prefs.view === 'settings') renderSettings(true); }
    catch (err) { toast(String(err), true); renderTabs(); }
  };
  // Followed on the window: moving the tab in the page would end a pointer capture on it.
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
  window.addEventListener('pointercancel', up);
}

function showView(v) {
  if (v !== 'settings' && !shownMachines().some(m => m.id === v)) v = shownMachines()[0]?.id || (library.machines.length ? 'settings' : null);
  prefs.view = v; savePrefs();
  for (const t of document.querySelectorAll('.tab')) t.classList.toggle('active', t.dataset.view === v);
  $('#view-library').classList.toggle('active', v !== 'settings');
  $('#view-settings').classList.toggle('active', v === 'settings');
  if (v === 'settings') { closeDrawer(); renderSettings(); }
  else { syncLibTools(); $('#library-scroll').scrollTop = 0; renderLibrary(); }
}

// ------------------------------------------------------------------------------------------------ library
const GROUPS = {
  none: { key: () => 'All Games' },
  genre: { key: g => g.genre || 'Other' },
  year: { key: g => g.year || 'Unknown year' },
  decade: { key: g => /^\d{4}$/.test(g.year) ? g.year.slice(0, 3) + '0s' : 'Unknown' },
  series: { key: g => g.series || 'Standalone', last: 'Standalone' },
  developer: { key: g => g.developer || 'Unknown' },
  letter: { key: g => { const c = g.title.replace(/^The /i, '')[0].toUpperCase(); return /[A-Z]/.test(c) ? c : '#'; } },
  favorite: { key: g => g.favorite ? 'Favorites' : 'Other Games', first: 'Favorites' },
  machine: { key: g => g.board_name || 'Unknown' },
};
const SORTS = {
  title: (a, b) => sortTitle(a).localeCompare(sortTitle(b)),
  year: (a, b) => (a.year || '9999').localeCompare(b.year || '9999') || SORTS.title(a, b),
  recent: (a, b) => (b.last_played || 0) - (a.last_played || 0) || SORTS.title(a, b),
  most: (a, b) => (b.play_count || 0) - (a.play_count || 0) || SORTS.title(a, b),
  machine: (a, b) => (a.board || '').localeCompare(b.board || '') || SORTS.title(a, b),
};
// "Unknown" (developer) and "Other" (genre) only stand in for a detail PortBox lacks: they group, but are not shown.
const known = v => v === 'Unknown' || v === 'Other' ? '' : v;
function sortTitle(g) { return g.title.replace(/^The /i, '').toLowerCase(); }
// "Machine" (CPS-1 / CPS-2 / CPS-3) is offered for the Capcom machines only, for now.
const machineOptionFor = view => view === 'cps';

function syncLibTools() {
  const lp = libPrefs();
  const offer = machineOptionFor(prefs.view);
  for (const o of document.querySelectorAll('.machine-opt')) o.hidden = !offer;
  if (!offer && lp.groupBy === 'machine') lp.groupBy = 'genre';
  if (!offer && lp.sortBy === 'machine') lp.sortBy = 'title';
  $('#group-by').value = lp.groupBy;
  $('#sort-by').value = lp.sortBy;
  $('#btn-fav-only').classList.toggle('on', lp.favOnly);
}

// A search looks through every game in PortBox, whatever tab is open; without one, the tab's machine is shown.
const searchText = () => $('#search').value.trim().toLowerCase();
function filteredGames() {
  const q = searchText();
  const lp = libPrefs();
  return library.games.filter(g => {
    if (!q && g.family !== prefs.view) return false;
    if (lp.favOnly && !g.favorite) return false;
    if (!q) return true;
    return [g.title, g.full_title, g.developer, g.genre, g.series, g.year, g.set, g.board_name, g.family_name].some(s => (s || '').toLowerCase().includes(q));
  });
}

function renderLibrary() {
  const root = $('#groups');
  const empty = $('#empty');
  if (!library.machines.length) {
    root.replaceChildren(welcome());
    empty.classList.add('hidden');
    $('#lib-title').replaceChildren('Welcome');
    visibleTiles = [];
    return;
  }
  const lp = libPrefs();
  const searching = !!searchText();
  $('#tabs').classList.toggle('searching', searching);
  const games = filteredGames().sort(SORTS[lp.sortBy] || SORTS.title);
  // Search results are grouped by machine, in the tabs' order.
  const order = library.machines.map(m => m.name);
  const mode = searching ? { key: g => g.family_name } : GROUPS[lp.groupBy] || GROUPS.none;
  const groups = new Map();
  for (const g of games) {
    const k = mode.key(g);
    if (!groups.has(k)) groups.set(k, []);
    groups.get(k).push(g);
  }
  const names = [...groups.keys()].sort((a, b) => {
    if (searching) return order.indexOf(a) - order.indexOf(b);
    if (a === mode.last || b === mode.first) return 1;
    if (b === mode.last || a === mode.first) return -1;
    if (a === '#') return -1;
    if (b === '#') return 1;
    return a.localeCompare(b, undefined, { numeric: true });
  });
  const keep = visibleTiles[focusIdx]?.dataset.id;
  root.replaceChildren();
  for (const name of names) {
    const list = groups.get(name);
    root.append(h('section', { class: 'group', 'data-name': lp.groupBy === 'none' && !searching ? 'All Games' : name, 'data-count': list.length },
      h('h2', { class: 'section-title group-head' }, name, h('span', { class: 'count' }, String(list.length))),
      h('div', { class: 'grid' }, list.map(tile))));
  }
  if (prefs.view === 'pc' && !searching) {
    const last = root.lastElementChild?.querySelector('.grid');
    const add = h('div', { class: 'tile add-tile', title: 'Choose a game\'s program (.exe)', onclick: addExeByPicker }, '+ Add a PC game');
    if (last) last.append(add); else root.append(h('div', { class: 'grid' }, add));
  }
  visibleTiles = [...root.querySelectorAll('.tile:not(.add-tile)')];
  focusIdx = keep ? visibleTiles.findIndex(t => t.dataset.id === keep) : -1;
  if (focusIdx >= 0) visibleTiles[focusIdx].classList.add('focus');
  empty.textContent = searching ? 'No game in PortBox matches.' : 'No game matches.';
  empty.classList.toggle('hidden', games.length > 0 || (prefs.view === 'pc' && !searching));
  updateHeadTitle();
}

function welcome() {
  return h('div', { class: 'welcome' },
    h('h2', {}, 'Welcome to PortBox'),
    h('div', {}, 'Add a folder of ports — a recompiler project, its .local\\ports, or a folder of cleaned ports — and its games are ' +
      'sorted into machines by their programs (NeoGeoPort.exe, NesPort.exe, CPS2Port.exe…). A single game folder works too. ' +
      'You can also drop folders on this window.'),
    h('button', { class: 'btn primary', onclick: addByPicker }, 'Add ports or a game…'),
    h('button', { class: 'btn', onclick: addExeByPicker }, 'Add a PC game (.exe)…'));
}

function tile(g) {
  const lp = libPrefs();
  const img = g.image ? [h('img', { class: 'fill', src: titleUrl(g), alt: '', loading: 'lazy', draggable: 'false' }),
    h('img', { src: titleUrl(g), alt: '', loading: 'lazy', draggable: 'false' })] : h('div', { class: 'noshot' }, g.title);
  const second = known(lp.groupBy === 'genre' ? g.developer : g.genre);
  const searching = !!searchText();
  const machine = searching ? (g.family === 'cps' ? g.board_name : null) : prefs.view === 'cps' && lp.groupBy !== 'machine' ? g.board_name : null;
  const meta = [g.year, machine, second].filter(Boolean).join(' · ');
  const el = h('div', { class: 'tile', 'data-id': g.id, tabindex: '-1', title: g.full_title },
    h('div', { class: 'shot' }, img,
      h('div', { class: 'badges' },
        g.running && h('span', { class: 'badge run' }, 'Running'),
        g.favorite && h('span', { class: 'badge fav' }, svg(ICON.star))),
      h('div', { class: 'play' }, h('span', {}, svg(ICON.play))),
      h('div', { class: 'corner' },
        h('button', { title: g.favorite ? 'Remove from favorites' : 'Add to favorites', onclick: e => { e.stopPropagation(); toggleFav(g); } },
          svg(g.favorite ? ICON.star : ICON.starOutline)),
        h('button', { title: 'Details and game settings', onclick: e => { e.stopPropagation(); openDrawer(g); } }, svg(ICON.gear)))),
    h('div', { class: 'cap' }, h('div', { class: 'name' }, g.title), h('div', { class: 'meta' }, meta || '\u00a0')));
  el.addEventListener('click', () => launch(g));
  el.addEventListener('contextmenu', e => { e.preventDefault(); openDrawer(g); });
  el.addEventListener('mouseenter', () => setFocus(visibleTiles.indexOf(el), false));
  return el;
}

// The header line names the group at the top of the scroll, where the example puts "GAMES & APPS".
function updateHeadTitle() {
  if (!library.machines.length) return;
  const scroller = $('#library-scroll');
  const groups = [...document.querySelectorAll('#groups .group')];
  let cur = groups[0];
  const top = scroller.getBoundingClientRect().top + 8;
  for (const g of groups) if (g.getBoundingClientRect().top <= top) cur = g;
  $('#lib-title').replaceChildren(cur ? cur.dataset.name : 'Games', h('span', { class: 'count' }, cur ? cur.dataset.count : '0'));
}

async function loadLibrary() {
  try { library = await api('library'); }
  catch (e) { toast(String(e), true); }
  if (library.theme !== undefined) applyTheme(library.theme);
  if (library.folded_sections) prefs.folded = library.folded_sections;
  if (library.image_fill !== undefined) {
    const fill = String(library.image_fill).trim();
    const blur = fill.toLowerCase() === 'blur';
    document.body.classList.toggle('fill-blur', blur);
    // Only a plain colour value: anything else falls back to black.
    const color = !blur && /^[#a-zA-Z0-9(),.%\s]+$/.test(fill) && CSS.supports('color', fill) ? fill : '#000';
    document.documentElement.style.setProperty('--image-fill', blur ? '#000' : color);
  }
  if (library.play_button_opacity !== undefined)
    document.documentElement.style.setProperty('--play-opacity', String(library.play_button_opacity / 100));
  renderTabs();
  if (!prefs.view || (prefs.view !== 'settings' && !shownMachines().some(m => m.id === prefs.view))) showView(null);
  else if (prefs.view === 'settings') renderSettings(true);
  else renderLibrary();
  if (drawerGame) {
    const g = library.games.find(x => x.id === drawerGame.id);
    if (g) { drawerGame = g; fillDrawerHead(); } else closeDrawer();
  }
}

async function launch(g) {
  if (g.running) return toast(`${g.title} is already running.`);
  const el = visibleTiles.find(t => t.dataset.id === g.id);
  el?.classList.add('launching');
  try { await api('launch', { id: g.id }); toast(`Starting ${g.title}…`); }
  catch (e) { toast(String(e), true); }
  setTimeout(() => el?.classList.remove('launching'), 1500);
  loadLibrary();
}

async function toggleFav(g) {
  try {
    g.favorite = await api('toggle_favorite', { id: g.id });
    renderLibrary();
    if (drawerGame && drawerGame.id === g.id) fillDrawerHead();
  } catch (e) { toast(String(e), true); }
}

// ------------------------------------------------------------------------------------------------ adding games and folders
async function addPaths(paths) {
  const before = new Set(library.games.map(g => g.id));
  for (const p of paths) {
    try {
      const r = await api('add_path', { path: p });
      const parts = Object.entries(r.counts).map(([id, n]) => `${n} ${r.names[id] || id}`);
      toast(r.kind === 'pc' ? 'Added to PC Ports.' : r.kind === 'game' ? `Added a game for ${parts[0].replace(/^1 /, '')}.` : `Added a ports folder: ${parts.join(', ')}.`);
    } catch (e) { toast(String(e), true); }
  }
  await loadLibrary();
  const fresh = library.games.filter(g => !before.has(g.id));
  if (fresh.length && prefs.view !== 'settings' && !fresh.some(g => g.family === prefs.view)) showView(fresh[0].family);
}
async function addExeByPicker() {
  const p = await api('pick_exe');
  if (p) addPaths([p]);
}
// The + button: what to add.
function addMenu(e) {
  e.stopPropagation();
  document.querySelector('.menu-pop')?.remove();
  const r = e.currentTarget.getBoundingClientRect();
  const close = () => { pop.remove(); document.removeEventListener('click', close); };
  const item = (t, sub, fn) => h('button', { onclick: () => { close(); fn(); } }, t, h('small', {}, sub));
  const pop = h('div', { class: 'menu-pop', style: `top:${r.bottom + 6}px;right:${Math.max(8, innerWidth - r.right)}px` },
    item('Ports folder or port…', 'Sorted into machines by their programs', addByPicker),
    item('PC game…', 'Any program (.exe), in PC Ports', addExeByPicker));
  document.body.append(pop);
  setTimeout(() => document.addEventListener('click', close));
}
async function addByPicker() {
  const p = await api('pick_folder', { title: 'Choose a game folder, or a folder of ports' });
  if (p) addPaths([p]);
}

// ------------------------------------------------------------------------------------------------ keyboard + controller navigation
function setFocus(i, scroll = true) {
  if (i < 0 || i >= visibleTiles.length) return;
  visibleTiles[focusIdx]?.classList.remove('focus');
  focusIdx = i;
  const el = visibleTiles[i];
  el.classList.add('focus');
  if (scroll) el.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
}
function moveFocus(dx, dy) {
  if (!visibleTiles.length) return;
  if (focusIdx < 0) return setFocus(0);
  const r0 = visibleTiles[focusIdx].getBoundingClientRect();
  const cx = r0.left + r0.width / 2, cy = r0.top + r0.height / 2;
  let best = -1, bestScore = Infinity;
  visibleTiles.forEach((t, i) => {
    if (i === focusIdx) return;
    const r = t.getBoundingClientRect();
    const x = r.left + r.width / 2 - cx, y = r.top + r.height / 2 - cy;
    const along = dx ? x * dx : y * dy;
    const across = dx ? Math.abs(y) : Math.abs(x);
    if (along <= 4) return;
    const score = along + across * 3;
    if (score < bestScore) { bestScore = score; best = i; }
  });
  if (best >= 0) setFocus(best);
}
function cycleTab(dir) {
  const views = shownMachines().map(m => m.id).concat('settings');
  const i = views.indexOf(prefs.view);
  showView(views[(i + dir + views.length) % views.length]);
}
function navAction(a) {
  if (capturing) return;
  const drawerOpen = $('#drawer').classList.contains('open');
  if (a === 'back') { if (drawerOpen) closeDrawer(); return; }
  if (a === 'prevTab') return cycleTab(-1);
  if (a === 'nextTab') return cycleTab(1);
  if (!isMachineView() || drawerOpen) {
    if (drawerOpen && a === 'accept') $('#d-play').click();
    return;
  }
  const g = () => library.games.find(x => x.id === visibleTiles[focusIdx]?.dataset.id);
  switch (a) {
    case 'left': moveFocus(-1, 0); break;
    case 'right': moveFocus(1, 0); break;
    case 'up': moveFocus(0, -1); break;
    case 'down': moveFocus(0, 1); break;
    case 'accept': if (g()) launch(g()); else setFocus(0); break;
    case 'details': if (g()) openDrawer(g()); break;
    case 'fav': if (g()) toggleFav(g()); break;
  }
}
document.addEventListener('keydown', e => {
  if (capturing) return;
  const typing = e.target.matches('input[type=search], input[type=text], select');
  if (e.key === 'Escape' && e.target.id === 'search' && e.target.value && !$('#drawer').classList.contains('open')) {
    e.target.value = ''; renderLibrary(); return; // Esc in the search box ends the search
  }
  if (e.key === 'Escape') { navAction('back'); return; }
  if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); if (!isMachineView()) cycleTab(1); $('#search').focus(); return; }
  if (e.ctrlKey && e.key === 'Tab') { e.preventDefault(); cycleTab(e.shiftKey ? -1 : 1); return; }
  if (typing) { if (e.key === 'ArrowDown' && e.target.id === 'search') { e.target.blur(); setFocus(0); e.preventDefault(); } return; }
  const map = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down', Enter: 'accept', i: 'details', f: 'fav' };
  if (map[e.key]) { e.preventDefault(); navAction(map[e.key]); }
});

// Controller: d-pad / left stick move, A plays, Y details, X favorite, B back, LB/RB switch tabs. Only while this
// window has the focus, no game runs and nothing is being captured, so playing a game or binding a setting never
// drives PortBox behind it.
// padMute: set when a capture ends, so the button that ended it (bound, or cancelled with) does nothing more here
// until every pad action is let go; while capturing or muted the held buttons are tracked, never acted on.
const padState = { held: {}, next: {}, mute: false };
function pollPads(t) {
  requestAnimationFrame(pollPads);
  if (!document.hasFocus() || library.games.some(g => g.running)) { padState.held = {}; return; }
  const pads = navigator.getGamepads ? [...navigator.getGamepads()].filter(Boolean) : [];
  const now = {};
  for (const p of pads) {
    const b = i => p.buttons[i]?.pressed;
    const ax = p.axes[0] || 0, ay = p.axes[1] || 0;
    if (b(14) || ax < -0.6) now.left = 1;
    if (b(15) || ax > 0.6) now.right = 1;
    if (b(12) || ay < -0.6) now.up = 1;
    if (b(13) || ay > 0.6) now.down = 1;
    if (b(0)) now.accept = 1;
    if (b(1)) now.back = 1;
    if (b(2)) now.fav = 1;
    if (b(3)) now.details = 1;
    if (b(4)) now.prevTab = 1;
    if (b(5)) now.nextTab = 1;
  }
  if (capturing || padState.mute) {
    if (!capturing && !Object.keys(now).length) padState.mute = false;
    padState.held = now;
    return;
  }
  for (const a of Object.keys(now)) {
    const repeat = ['left', 'right', 'up', 'down'].includes(a);
    if (!padState.held[a]) { navAction(a); padState.next[a] = t + 380; }
    else if (repeat && t >= padState.next[a]) { navAction(a); padState.next[a] = t + 110; }
  }
  padState.held = now;
}
requestAnimationFrame(pollPads);

// ------------------------------------------------------------------------------------------------ settings rows
// ctx: { mode: 'global' | 'game', get(s,k), set(s,k,value|null), global(s,k) }
function settingRow(row, ctx) {
  if (row.heading) return h('div', { class: 'row heading' }, row.heading);
  if (row.divider) return h('div', { class: 'row divider' });
  const own = ctx.get(row.s, row.k);
  const names = ctx.names || null; // a machine's console button names, for its pad rows
  const glob = ctx.mode === 'game' ? ctx.global(row.s, row.k) : undefined;
  const locked = glob !== undefined;
  const unset = ctx.mode === 'global' ? own === undefined : false;
  const value = locked ? glob : own !== undefined ? own : row.def;
  const set = v => ctx.set(row.s, row.k, v);
  let control;
  switch (row.type) {
    case 'toggle': {
      const on = value !== '0' && value !== 0;
      control = h('button', { class: 'switch' + (on ? ' on' : ''), onclick: () => set(on ? '0' : '1') });
      break;
    }
    case 'select':
      control = selectOf(row.opts, value, set);
      break;
    case 'range': {
      const out = h('output', {}, displayValue(row, value));
      const inp = h('input', { type: 'range', min: row.min, max: row.max, step: row.step, value });
      inp.addEventListener('input', () => (out.textContent = displayValue(row, inp.value)));
      inp.addEventListener('change', () => set(row.decimals ? Number(inp.value).toFixed(row.decimals) : inp.value));
      control = h('div', { class: 'rng' }, inp, out);
      break;
    }
    case 'key':
      control = h('button', { class: 'bind', onclick: () => captureKey(row, ctx) }, keyName(value));
      break;
    // Controller rows scan button presses like the keyboard rows scan keys: the button shows the current binding,
    // clicking it opens the capture overlay, and a controller button pressed there binds the row.
    case 'padbind':
      control = h('button', { class: 'bind', onclick: () => capturePad(row, set, false) }, displayValue(row, value, names));
      break;
    case 'padnum':
    case 'shortcut':
      control = h('button', { class: 'bind', onclick: () => capturePad(row, v => set(v.replace('button:', '')), true) }, displayValue(row, value));
      break;
  }
  let state = null;
  if (ctx.mode === 'global' && unset) state = h('span', { class: 'state game', title: 'Each game uses its own setting' }, 'Game setting');
  const where = locked && ctx.where ? ctx.where(row.s, row.k) : '';
  if (locked) state = h('span', { class: 'state global',
    title: where === 'platform' ? 'This machine\'s tab in Settings decides it for every game of that machine' : 'Settings decide this for every game' },
    where === 'platform' ? 'Platform' : 'Global');
  const canReset = ctx.mode === 'global' ? !unset : (!locked && own !== undefined && String(own) !== String(row.def));
  const reset = h('button', { class: 'reset', title: ctx.mode === 'global' ? 'Back to each game\'s own setting' : 'Back to the default',
    style: canReset ? '' : 'visibility:hidden', onclick: () => set(null) }, svg(ICON.reset));
  return h('div', { class: 'row' + (unset ? ' unset' : '') + (locked ? ' locked' : '') },
    h('div', { class: 'lbl' }, h('div', { class: 't' }, row.label), row.hint && h('div', { class: 'h' }, row.hint)),
    h('div', { class: 'ctl' }, state, control, reset));
}
function selectOf(opts, value, set) {
  const s = h('select', {}, opts.map(([v, l]) => h('option', { value: v }, l)));
  if (!opts.some(o => o[0] === String(value))) s.append(h('option', { value }, String(value)));
  s.value = String(value);
  s.addEventListener('change', () => set(s.value));
  return s;
}

// Capturing a key binding. Scans the keyboard — its scancode is what the ports' key fields hold — and, while the
// overlay is open, the controller too: a button pressed there binds the row's controller counterpart (row.pad),
// the way the ports' own pause-menu capture does (keyboard to <name>_key, controller to the pad binding).
// Ending a capture: the press that ended it only binds (or cancels). Its key's auto-repeats and its keyup — which would
// click the still-focused bind button for Space — are swallowed until it is released, and the pads stay muted until
// their buttons are let go (pollPads).
function endCapture(code) {
  capturing = null;
  padState.mute = true;
  if (!code) return;
  const eat = e => {
    if (e.code !== code) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.type === 'keyup') { window.removeEventListener('keydown', eat, true); window.removeEventListener('keyup', eat, true); }
  };
  window.addEventListener('keydown', eat, true);
  window.addEventListener('keyup', eat, true);
}
function captureKey(row, ctx) {
  const box = $('#capture');
  const set = v => ctx.set(row.s, row.k, v);
  $('.capture-title', box).textContent = `Press a key for ${row.label}`;
  $('.capture-hint', box).textContent = 'Esc cancels · Backspace clears';
  box.classList.remove('hidden');
  let live = true;
  const done = code => { live = false; box.classList.add('hidden'); window.removeEventListener('keydown', capturing, true); endCapture(code); };
  capturing = e => {
    e.preventDefault();
    e.stopPropagation();
    if (e.code === 'Escape') return done(e.code);
    if (e.code === 'Backspace') { done(e.code); return set(row.none || '0'); }
    const sc = SDL_KEYS[e.code];
    if (!sc) { $('.capture-hint', box).textContent = `${e.code} is not a key the ports know. Try another.`; return; }
    done(e.code);
    set(String(sc));
  };
  window.addEventListener('keydown', capturing, true);
  const pad = row.pad;
  if (!pad) return;
  $('.capture-hint', box).textContent = 'Esc cancels · Backspace clears · a controller button binds its controller row';
  const before = new Set();
  let first = true;
  const tick = () => {
    if (!live) return;
    for (const p of [...(navigator.getGamepads?.() || [])].filter(Boolean)) {
      p.buttons.forEach((b, i) => {
        const id = p.index + ':' + i;
        if (first) { if (b.pressed) before.add(id); return; }
        if (!b.pressed) { before.delete(id); return; }
        if (before.has(id) || !live) return;
        const v = STD_TO_SDL[i];
        if (!v) return;
        const axis = !v.startsWith('button:');
        if (axis && pad.type !== 'padbind') return;   // hotkeys and the PCE pads take buttons only
        done();
        // padbind rows store button:N / axis:x:+ like the pad capture does; hotkey and PCE rows store the bare number
        ctx.set(pad.s, pad.k, pad.type === 'padbind' ? v : v.replace('button:', ''));
      });
    }
    first = false;
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}

function capturePad(row, set, buttonsOnly) {
  const box = $('#capture');
  $('.capture-title', box).textContent = `Press a controller button for ${row.label}`;
  $('.capture-hint', box).textContent = 'Esc cancels · Backspace clears';
  box.classList.remove('hidden');
  const before = new Set();
  let first = true;
  const keyCancel = e => {
    e.preventDefault();   // other keys do nothing here: no click on the focused bind button, no navigation
    e.stopPropagation();
    if (e.code !== 'Escape' && e.code !== 'Backspace') return;
    done(e.code);
    if (e.code === 'Backspace') set(row.none || 'none');
  };
  const done = code => { box.classList.add('hidden'); window.removeEventListener('keydown', keyCancel, true); endCapture(code); };
  capturing = keyCancel;
  window.addEventListener('keydown', keyCancel, true);
  const tick = () => {
    if (!capturing) return;
    const pads = [...(navigator.getGamepads?.() || [])].filter(Boolean);
    for (const p of pads) {
      p.buttons.forEach((b, i) => {
        const id = p.index + ':' + i;
        if (first) { if (b.pressed) before.add(id); return; }
        if (!b.pressed) { before.delete(id); return; }
        if (before.has(id) || !capturing) return;
        const v = STD_TO_SDL[i];
        if (!v || (buttonsOnly && !v.startsWith('button:'))) return;
        done();
        set(v);
      });
    }
    first = false;
    requestAnimationFrame(tick);
  };
  if (!navigator.getGamepads || ![...navigator.getGamepads()].some(Boolean))
    $('.capture-hint', box).textContent = 'No controller seen yet: press any button on it. Esc cancels';
  requestAnimationFrame(tick);
}

// ------------------------------------------------------------------------------------------------ global settings page
// A category's keys live in global.ini under its scope: none (every machine), a machine ("cps") or a board ("cps2").
const scoped = (scope, s) => scope ? scope + '/' + s : s;
let saveTimer = null;
function globalCtx(scope) {
  return {
    mode: 'global',
    names: (scope && MACHINES[scope]?.padNames) || null, // console names only where the scope is a machine that has them
    get: (s, k) => globalCfg[scoped(scope, s)]?.[k],
    set: (s, k, v) => {
      const sec = scoped(scope, s);
      if (v === null) { if (globalCfg[sec]) delete globalCfg[sec][k]; }
      else (globalCfg[sec] ||= {})[k] = String(v);
      renderSettings(true);
      clearTimeout(saveTimer);
      saveTimer = setTimeout(saveGlobal, 250);
    },
  };
}
async function saveGlobal() {
  try { await api('set_global', { values: globalCfg }); }
  catch (e) { toast('Could not save Settings: ' + e, true); }
}
function setCount(cat) { return cat.rows.filter(r => r.s && globalCfg[scoped(cat.scope, r.s)]?.[r.k] !== undefined).length; }
function clearCat(cat) { for (const r of cat.rows) if (r.s && globalCfg[scoped(cat.scope, r.s)]) delete globalCfg[scoped(cat.scope, r.s)][r.k]; }

// Sections of the settings page, in the order they apply: the global layer (every machine), then each machine's
// platform layer (its own categories plus the shared ones, scoped to it), then the launcher.
function settingsSections() {
  const out = [{ id: 'all', title: 'Global', cats: COMMON.map(c => ({ ...c, scope: '' })) }];
  for (const m of library.machines) {
    const cats = machineCategories(m.id, null)
      .filter(c => !c.scope || c.scope === m.id || m.boards.some(b => b[0] === c.scope))
      .concat(commonFor(m.id, m.id));
    if (cats.length) out.push({ id: m.id, title: m.name, cats });
  }
  return out;
}

// Global Settings has a tab per machine (Global first, PortBox last); the left nav lists the open tab's cards.
function settingsTabs() {
  const tabs = settingsSections().map(sec => ({ id: sec.id, title: sec.title, sec }));
  tabs.push({ id: 'portbox', title: 'PortBox' });
  return tabs;
}

function renderSettings(keepScroll = false) {
  const scroller = $('#settings-scroll');
  const y = scroller.scrollTop;
  const sections = settingsSections();
  const tabs = settingsTabs();
  if (!tabs.some(t => t.id === prefs.settingsTab)) prefs.settingsTab = 'all';
  const tab = tabs.find(t => t.id === prefs.settingsTab);
  const secCount = sec => sec.cats.reduce((b, c) => b + setCount(c), 0);

  const btns = tabs.map(t => {
    const n = t.sec ? secCount(t.sec) : 0;
    return h('button', { class: t.id === tab.id ? 'active' : '', title: n ? `${n} set globally` : null,
      onclick: () => { prefs.settingsTab = t.id; savePrefs(); $('#settings-scroll').scrollTop = 0; renderSettings(); } },
      t.title, n ? h('span', { class: 'n' }, String(n)) : null);
  });
  const sep = () => h('span', { class: 'sep' });
  // Global | each machine | PortBox
  $('#stabs').replaceChildren(btns[0], sep(), ...btns.slice(1, -1), ...(btns.length > 2 ? [sep()] : []), btns[btns.length - 1]);
  $('#stabs .active')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });

  const nav = $('#snav');
  nav.classList.toggle('collapsed', !!prefs.navCollapsed);
  const fold = h('button', { class: 'snav-fold', title: prefs.navCollapsed ? 'Show the list' : 'Hide the list',
    onclick: () => { prefs.navCollapsed = !prefs.navCollapsed; savePrefs(); renderSettings(true); } },
    svg('M15.41 16.59L10.83 12l4.58-4.59L14 6l-6 6 6 6z'));
  nav.replaceChildren(h('div', { class: 'snav-top' }, h('div', { class: 'snav-title' }, tab.title), fold));
  const navItem = (id, title, n) => nav.append(h('button', { 'data-card': id, onclick: () => {
    const card = $('#' + id);
    if (card?.classList.contains('folded')) { card.classList.remove('folded'); prefs.folded = (prefs.folded || []).filter(x => x !== id); saveFolded(); }
    card?.scrollIntoView({ behavior: 'smooth' });
  } },
    title, n ? h('span', { class: 'n', title: `${n} set globally` }, String(n)) : null));

  const cards = [];
  if (tab.id === 'all') {
    const total = sections.reduce((a, s) => a + secCount(s), 0);
    cards.push(h('div', { class: 'card', id: 'card-intro' },
      h('div', { class: 'card-head' }, h('h3', {}, 'How settings apply'),
        h('div', { class: 'actions' }, h('button', { class: 'btn small', disabled: total ? null : true,
          onclick: () => { if (confirm('Clear every global setting, on every machine? Each game then uses its own settings again.')) { globalCfg = {}; renderSettings(true); saveGlobal(); } } },
          'Use game settings for all'))),
      h('div', { class: 'intro', html:
        'A setting chosen here is used by <b>every game</b>, over the game\'s own. <b>Global</b> settings reach every machine\'s ports ' +
        '(PC Engine ports, whose host differs, take only its screen mode, window scale, filter, pacing, overlay, sound and menu settings); ' +
        'a machine\'s tab overrides the Global ones for its own ports — controls plus the same Display, Audio, Hotkeys & States, ' +
        'Rewind and In-Game Menu & Cheats — and a game\'s <b>⚙</b> panel in the library overrides both for that one game. ' +
        'A setting left on <b>Game setting</b> lets each game use its own (the one in its ESC menu).' +
        `<br>${total ? `<b>${total}</b> setting${total > 1 ? 's are' : ' is'} set globally now, on all tabs.` : 'Nothing is set globally yet: each game uses its own settings.'}` })));
    navItem('card-intro', 'How settings apply');
  }
  if (tab.sec) {
    for (const cat of tab.sec.cats) {
      const ctx = globalCtx(cat.scope);
      const n = setCount(cat);
      const id = `card-${tab.id}-${cat.id}`;
      navItem(id, cat.title, n);
      cards.push(h('div', { class: 'card', id },
        h('div', { class: 'card-head' }, h('h3', {}, cat.title),
          h('div', { class: 'actions' }, n ? h('button', { class: 'btn small', onclick: () => { clearCat(cat); renderSettings(true); saveGlobal(); } }, 'Use game settings') : null)),
        h('div', { class: 'card-body' }, cat.rows.map(r => settingRow(r, ctx)))));
    }
  }
  if (tab.id === 'portbox') {
    cards.push(foldersCard(), tabsCard(), appearanceCard(), dataCard());
    navItem('card-launcher-folders', 'Ports & Games');
    navItem('card-launcher-tabs', 'Machine Tabs');
    navItem('card-appearance', 'Appearance');
    navItem('card-data', 'Import / Export');
  }
  $('#spanel').replaceChildren(...cards);
  // Every card's head folds its body, so the pane stays short; the folded ids live in prefs and survive restarts.
  for (const card of $('#spanel').children) {
    const head = $('.card-head', card);
    if (!head || !card.id) continue;
    const fold = () => {
      const folded = card.classList.toggle('folded');
      prefs.folded = folded ? [...new Set([...(prefs.folded || []), card.id])] : (prefs.folded || []).filter(x => x !== card.id);
      saveFolded();
    };
    head.addEventListener('click', e => { if (!e.target.closest('button') && !e.target.closest('.actions')) fold(); });
    if ((prefs.folded || []).includes(card.id)) card.classList.add('folded');
    const ic = svg(ICON.down);
    ic.classList.add('fold-ic');
    head.prepend(ic);
  }
  if (keepScroll) scroller.scrollTop = y;
  updateSettingsNav();
}

function machineTags(counts) {
  return Object.entries(counts).map(([id, n]) => h('span', { class: 'tag' }, h('b', {}, String(n)), ' ' + machineName(id)));
}
function foldersCard() {
  const rows = library.folders.map(f => h('div', { class: 'list-row' },
    h('div', { class: 'grow' }, h('div', { class: 'path' + (f.found ? '' : ' missing'), title: f.path }, f.path),
      h('div', { class: 'sub' }, f.found ? (Object.keys(f.counts).length ? '' : 'No ports in it') : 'Not found')),
    ...machineTags(f.counts),
    h('button', { class: 'reset', title: 'Open', onclick: () => api('open_folder', { path: f.path }).catch(e => toast(String(e), true)) }, svg('M10 4H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8l-2-2z')),
    h('button', { class: 'reset', title: 'Remove from PortBox (the folder stays)', onclick: () => removePath(f.path) }, svg(ICON.close))));
  const added = library.added.map(p => {
    const g = library.games.find(x => x.added && x.dir.toLowerCase() === p.toLowerCase());
    return h('div', { class: 'list-row' },
      h('div', { class: 'grow' }, h('div', { class: 'path', title: p }, g ? g.title : p), h('div', { class: 'sub' }, g ? p : 'Not found')),
      g ? h('span', { class: 'tag' }, machineName(g.family)) : null,
      h('button', { class: 'reset', title: 'Remove from PortBox (the folder stays)', onclick: () => removePath(p) }, svg(ICON.close)));
  });
  const pcRows = library.games.filter(g => g.family === 'pc').map(g => h('div', { class: 'list-row' },
    h('div', { class: 'grow' }, h('div', { class: 'path', title: g.program }, g.title), h('div', { class: 'sub' }, g.program)),
    h('button', { class: 'reset', title: 'Remove from PortBox (the program stays)',
      onclick: async () => { try { await api('remove_pc_game', { id: g.id }); await loadLibrary(); renderSettings(true); } catch (e) { toast(String(e), true); } } }, svg(ICON.close))));
  return h('div', { class: 'card', id: 'card-launcher-folders' },
    h('div', { class: 'card-head' }, h('h3', {}, 'Ports & Games'),
      h('div', { class: 'actions' }, h('button', { class: 'btn small primary', onclick: addByPicker }, 'Add ports…'),
        h('button', { class: 'btn small', onclick: addExeByPicker }, 'Add PC game…'))),
    h('div', { class: 'intro' }, 'Ports folders are searched for ports, and each port goes to its machine\'s tab by its program ' +
      '(NeoGeoPort.exe → Neo Geo, NesPort.exe → Nintendo NES, CPS1/CPS2/Cps3Port.exe → Capcom CPS); a PC Engine port by the ' +
      'pce-dragdrop-port.json its script leaves, and it starts through that script, as its Play.bat does. A recompiler project, its ' +
      '.local\\ports, a folder of ports cleaned by Clean-Ports.ps1, or a folder of machine folders all work. A game folder is added ' +
      'on its own. Dropping folders on the window adds them too.'),
    h('div', { class: 'card-body' },
      h('div', { class: 'row heading' }, 'Ports folders'),
      rows.length ? rows : h('div', { class: 'list-row sub' }, 'None yet.'),
      h('div', { class: 'row heading' }, 'Games added on their own'),
      added.length ? added : h('div', { class: 'list-row sub' }, 'None.'),
      h('div', { class: 'row heading' }, 'Removed from PortBox'),
      library.removed.length ? library.removed.map(p => h('div', { class: 'list-row' },
        h('div', { class: 'grow' }, h('div', { class: 'path', title: p }, p.split(/[\\/]/).pop()), h('div', { class: 'sub' }, p)),
        h('button', { class: 'btn small', onclick: async () => {
          try { await api('restore_game', { dir: p }); await loadLibrary(); renderSettings(true); toast('Back in PortBox.'); }
          catch (e) { toast(String(e), true); } } }, 'Restore')))
        : h('div', { class: 'list-row sub' }, 'None. A game removed with its ⚙ panel\'s Remove from PortBox is listed here.'),
      h('div', { class: 'row heading' }, 'PC games'),
      pcRows.length ? pcRows : h('div', { class: 'list-row sub' }, 'None. Add any game\'s program (.exe): it goes to the PC Ports tab.'),
      h('div', { class: 'row heading' }, 'Data'),
      h('div', { class: 'list-row' }, h('div', { class: 'grow' }, h('div', { class: 'path' }, library.data_dir),
        h('div', { class: 'sub' }, 'global.ini, favorites and play times, title screens you chose')),
        h('button', { class: 'btn small', onclick: () => api('open_folder', {}).catch(e => toast(String(e), true)) }, 'Open'))));
}
async function removePath(p) {
  try { await api('remove_path', { path: p }); await loadLibrary(); toast('Removed from PortBox. Nothing was deleted.'); }
  catch (e) { toast(String(e), true); }
}

function tabsCard() {
  const ms = library.machines;
  const save = async (order, hidden) => {
    try { await api('set_tabs', { order, hidden }); await loadLibrary(); renderSettings(true); }
    catch (e) { toast(String(e), true); }
  };
  const order = ms.map(m => m.id);
  const hidden = ms.filter(m => m.hidden).map(m => m.id);
  const move = (i, d) => { const o = order.slice(); [o[i], o[i + d]] = [o[i + d], o[i]]; save(o, hidden); };
  return h('div', { class: 'card', id: 'card-launcher-tabs' },
    h('div', { class: 'card-head' }, h('h3', {}, 'Machine Tabs')),
    h('div', { class: 'intro' }, 'The order of the machines along the top (and of their tabs here): drag a tab along the top, or use the arrows. ' +
      'It is saved as tab_order in data\\portbox.json. Settings stays last.'),
    h('div', { class: 'card-body' }, ms.length ? ms.map((m, i) => h('div', { class: 'list-row' },
      h('div', { class: 'order-btns' },
        h('button', { title: 'Move left', disabled: i === 0 ? true : null, onclick: () => move(i, -1) }, svg(ICON.up)),
        h('button', { title: 'Move right', disabled: i === ms.length - 1 ? true : null, onclick: () => move(i, 1) }, svg(ICON.down))),
      h('div', { class: 'grow' }, h('div', {}, m.name), h('div', { class: 'sub' }, `${m.count} games · ${m.boards.map(b => b[1]).join(', ')}`)),
      h('span', { class: 'sub' }, m.hidden ? 'Hidden' : 'Shown'),
      h('button', { class: 'switch' + (m.hidden ? '' : ' on'), title: 'Show this tab',
        onclick: () => save(order, m.hidden ? hidden.filter(x => x !== m.id) : hidden.concat(m.id)) })))
      : h('div', { class: 'list-row sub' }, 'No machines yet: add a ports folder.')));
}

// The themes, each shown as a small picture of PortBox in its colours; a click applies and saves it (theme in
// data\portbox.json).
function appearanceCard() {
  const current = (THEMES.find(t => t.name.toLowerCase() === String(library.theme || '').toLowerCase()) || THEMES[0]).name;
  const swatch = t => {
    const v = { '--bg': '#121212', '--panel': '#1e1e1e', '--bar-top': '#1f1f1f', '--text': '#e8e8e8', '--text-3': '#6f6f6f', '--accent': '#76b900', '--accent-2': '#8fd400', ...themeVars(t) };
    const style = Object.entries(v).map(([k, x]) => `${k}:${x}`).join(';');
    return h('button', { class: 'theme-card' + (t.name === current ? ' on' : ''), style, title: `Use ${t.name}`,
      onclick: async () => {
        applyTheme(t.name);
        try { await api('set_theme', { theme: t.name }); library.theme = t.name; renderSettings(true); }
        catch (e) { toast(String(e), true); }
      } },
      h('div', { class: 'theme-pic' },
        h('div', { class: 'tp-bar' }, h('span', { class: 'tp-logo' }), h('span', { class: 'tp-tab on' }), h('span', { class: 'tp-tab' }), h('span', { class: 'tp-tab' })),
        h('div', { class: 'tp-tiles' }, h('span', {}), h('span', { class: 'on' }), h('span', {}))),
      h('div', { class: 'theme-name' }, h('span', { class: 'dot' }), t.name, t.name === current ? h('span', { class: 'now' }, 'In use') : null));
  };
  return h('div', { class: 'card', id: 'card-appearance' },
    h('div', { class: 'card-head' }, h('h3', {}, 'Appearance')),
    h('div', { class: 'intro' }, 'PortBox\'s colours. Obsidian, Cobalt, Emerald, Amber and Crimson are the palettes of SuperWonders\' ' +
      'overlay; Gold and Silver are PortBox\'s own. The choice is kept as theme in data\\portbox.json.'),
    h('div', { class: 'card-body theme-grid' }, THEMES.map(swatch)));
}

// All of PortBox's data as one .zip: data\ (portbox.json, library.json, global.ini, chosen title screens) and the
// library's view choices kept in this page (portbox.prefs). Importing one replaces them; what was there goes to
// data\backups\ first.
function dataCard() {
  const doExport = async () => {
    try {
      const r = await api('export_data', { uiPrefs: localStorage.getItem('portbox.prefs') || '' });
      if (r) toast(`Exported to ${r}.`);
    } catch (e) { toast('Export failed: ' + e, true); }
  };
  const doImport = async () => {
    if (!confirm('Import PortBox\'s data from an export?\n\nIt replaces the ports folders, games, tab order, theme, favorites, play times, ' +
      'Settings and chosen title screens. What is there now is kept in data\\backups\\ first.')) return;
    try {
      const r = await api('import_data');
      if (!r) return;
      if (r.ui_prefs) localStorage.setItem('portbox.prefs', r.ui_prefs);
      sessionStorage.setItem('portbox.toast', `Imported. The data it replaced is in ${r.backup}.`);
      location.reload(); // everything shown comes from the new data
    } catch (e) { toast('Import failed: ' + e, true); }
  };
  return h('div', { class: 'card', id: 'card-data' },
    h('div', { class: 'card-head' }, h('h3', {}, 'Import / Export'),
      h('div', { class: 'actions' },
        h('button', { class: 'btn small primary', onclick: doExport }, 'Export…'),
        h('button', { class: 'btn small', onclick: doImport }, 'Import…'))),
    h('div', { class: 'intro', html:
      'One <b>.zip</b> holds all of PortBox\'s data: its ports folders and games (portbox.json: PC games, removed games, tab order, theme, ' +
      'play button and picture settings), favorites and play times (library.json), Settings (global.ini), the title screens ' +
      'you chose, and the library\'s view choices (grouping, sorting, tile size). <b>Import</b> replaces all of it; what was there ' +
      'is first kept in <b>data\\backups\\</b>. Folders are kept as paths, so an export moved to another PC finds its ports only ' +
      'where they are at the same places.' }));
}

function updateSettingsNav() {
  const scroller = $('#settings-scroll');
  const top = scroller.getBoundingClientRect().top + 40;
  let cur = null;
  const cards = [...scroller.querySelectorAll('.card[id]')];
  for (const c of cards) if (c.getBoundingClientRect().top <= top) cur = c.id;
  // At the bottom, the last card is the one being read, though it cannot scroll up to the top.
  if (cards.length && scroller.scrollTop > 0 && scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 4) cur = cards[cards.length - 1].id;
  for (const b of document.querySelectorAll('#snav button')) b.classList.toggle('active', b.dataset.card === cur);
}

// ------------------------------------------------------------------------------------------------ game drawer
function ago(ts) {
  if (!ts) return 'Never';
  const s = Date.now() / 1000 - ts;
  if (s < 90) return 'Just now';
  if (s < 3600) return Math.round(s / 60) + ' min ago';
  if (s < 86400) return Math.round(s / 3600) + ' h ago';
  if (s < 86400 * 30) return Math.round(s / 86400) + ' days ago';
  return new Date(ts * 1000).toLocaleDateString();
}
function playtime(s) {
  if (!s) return '—';
  const hrs = Math.floor(s / 3600), m = Math.round((s % 3600) / 60);
  return hrs ? `${hrs} h ${m} min` : `${Math.max(1, m)} min`;
}

function drawerCats(g) {
  return commonFor(g.family).concat(machineCategories(g.family, g.board));
}
function fillDrawerHead() {
  const g = drawerGame;
  const img = $('#d-img');
  for (const i of [img, $('#d-fill')]) {
    if (titleUrl(g)) { i.src = titleUrl(g); i.style.visibility = ''; } else { i.removeAttribute('src'); i.style.visibility = 'hidden'; }
  }
  $('#d-title').textContent = g.title;
  $('#d-sub').textContent = g.full_title !== g.title ? g.full_title : known(g.developer);
  const chip = (k, v) => v ? h('span', { class: 'chip' }, k + ' ', h('b', {}, String(v))) : null;
  $('#d-chips').replaceChildren(...[chip('Machine', g.board_name), chip('Year', g.year), chip(g.family === 'pc' ? 'Platform' : 'Developer', known(g.developer)), chip('Genre', known(g.genre)),
    chip('Series', g.series), chip('Set', g.set)].filter(Boolean));
  const play = $('#d-play');
  play.disabled = g.running;
  play.lastChild.textContent = g.running ? 'Running' : 'Play';
  $('#d-fav').replaceChildren(svg(g.favorite ? ICON.star : ICON.starOutline), g.favorite ? 'Favorite' : 'Add to favorites');
  $('#d-stats').replaceChildren(
    h('div', {}, 'Played', h('b', {}, String(g.play_count || 0) + (g.play_count === 1 ? ' time' : ' times'))),
    h('div', {}, 'Last played', h('b', {}, ago(g.last_played))),
    h('div', {}, 'Play time', h('b', {}, playtime(g.playtime_secs))));
}

async function openDrawer(g) {
  drawerGame = g;
  fillDrawerHead();
  try { drawerCfg = await api('get_game_settings', { id: g.id }); }
  catch (e) { drawerCfg = {}; toast(String(e), true); }
  if (!drawerCats(g).some(c => c.id === drawerCat)) drawerCat = 'display';
  const pc = g.family === 'pc';
  $('#d-set-title').textContent = pc ? 'PC Game' : 'Game Settings';
  $('#d-set-note').innerHTML = pc ? 'PortBox knows only what is here. The game keeps its own settings; PortBox\'s Settings do not reach it.'
    : 'These are this game\'s own settings. A setting chosen in <b>Settings</b> wins over the game\'s own and is shown locked here.';
  if (pc) renderPcForm(); else renderDrawerSettings();
  $('#drawer').classList.add('open');
  $('#drawer-veil').classList.add('open');
  $('#drawer').setAttribute('aria-hidden', 'false');
  $('.drawer-body').scrollTop = 0;
}
function closeDrawer() {
  $('#drawer').classList.remove('open');
  $('#drawer-veil').classList.remove('open');
  $('#drawer').setAttribute('aria-hidden', 'true');
  drawerGame = null;
}
// A PC game's details, all editable, and its launch options.
function renderPcForm() {
  const g = drawerGame;
  const field = (k, label, value, hint) => h('div', { class: 'row' },
    h('div', { class: 'lbl' }, h('div', { class: 't' }, label), hint && h('div', { class: 'h' }, hint)),
    h('div', { class: 'ctl' }, h('input', { type: 'text', 'data-k': k, value: value || '', spellcheck: 'false' })));
  const form = h('div', { class: 'card pc-form' }, h('div', { class: 'card-body' },
    field('title', 'Title', g.title, 'Empty: the program\'s folder name'),
    field('year', 'Year', g.year),
    field('developer', 'Platform', known(g.developer)),
    field('genre', 'Genre', known(g.genre), 'Groups it under Genre'),
    field('series', 'Series', g.series),
    field('args', 'Launch options', g.args, 'Passed to the program as typed, e.g. -windowed'),
    h('div', { class: 'row' }, h('div', { class: 'lbl' }, h('div', { class: 't' }, 'Program'), h('div', { class: 'h path', title: g.program }, g.program))),
    h('div', { class: 'actions' },
      h('button', { class: 'btn', onclick: detect, title: 'Guess it from what lies beside the program: a ROM or disc image, or a console\'s unpacked folders' }, 'Detect Platform'),
      h('button', { class: 'btn primary', onclick: savePc }, 'Save'))));
  // Fills in Platform (not saved until Save).
  async function detect() {
    try {
      const o = await api('detect_origin', { id: g.id });
      if (!o) { toast('Nothing beside the program tells its platform.'); return; }
      form.querySelector('input[data-k="developer"]').value = o.machine;
      toast(`${o.machine}, from ${o.from}. Save to keep it.`);
    } catch (e) { toast(String(e), true); }
  }
  form.addEventListener('keydown', e => { if (e.key === 'Enter') savePc(); if (e.key !== 'Escape') e.stopPropagation(); });
  $('#d-cats').replaceChildren();
  $('#d-settings').replaceChildren(form);
  async function savePc() {
    const info = { exe: '' };
    for (const i of form.querySelectorAll('input[data-k]')) info[i.dataset.k] = i.value.trim();
    try { await api('set_pc_game', { id: g.id, info }); await loadLibrary(); toast('Saved.'); }
    catch (e) { toast(String(e), true); }
  }
}

function renderDrawerSettings() {
  const g = drawerGame;
  const cats = drawerCats(g);
  $('#d-cats').replaceChildren(...cats.map(c => h('button', { class: c.id === drawerCat ? 'active' : '',
    onclick: () => { drawerCat = c.id; renderDrawerSettings(); } }, c.title.replace('Controls — ', ''))));
  const cat = cats.find(c => c.id === drawerCat) || cats[0];
  const ctx = {
    mode: 'game',
    names: machineDef(g.family).padNames || null,
    get: (s, k) => drawerCfg[s]?.[k],
    // A row locked by the platform layer shows that value; failing it, the global one.
    global: (s, k) => globalCfg[scoped(g.family, s)]?.[k] ?? globalCfg[scoped(cat.scope, s)]?.[k],
    where: (s, k) => (globalCfg[scoped(g.family, s)]?.[k] !== undefined ? 'platform' : 'global'),
    set: async (s, k, v) => {
      try {
        await api('set_game_settings', { id: g.id, values: { [s]: { [k]: v === null ? '' : String(v) } } });
        if (v === null) { if (drawerCfg[s]) delete drawerCfg[s][k]; } else (drawerCfg[s] ||= {})[k] = String(v);
        renderDrawerSettings();
      } catch (e) { toast(String(e), true); }
    },
  };
  $('#d-settings').replaceChildren(h('div', { class: 'card' }, h('div', { class: 'card-body' }, cat.rows.map(r => settingRow(r, ctx)))));
}

// ------------------------------------------------------------------------------------------------ wiring
function wire() {
  $('#tile-size').value = prefs.tile;
  document.documentElement.style.setProperty('--tile', prefs.tile + 'px');
  $('#group-by').addEventListener('change', e => { libPrefs().groupBy = e.target.value; savePrefs(); $('#library-scroll').scrollTop = 0; renderLibrary(); });
  $('#sort-by').addEventListener('change', e => { libPrefs().sortBy = e.target.value; savePrefs(); renderLibrary(); });
  $('#search').addEventListener('input', () => { $('#library-scroll').scrollTop = 0; renderLibrary(); });
  $('#btn-fav-only').addEventListener('click', e => { const lp = libPrefs(); lp.favOnly = !lp.favOnly; savePrefs(); e.currentTarget.classList.toggle('on', lp.favOnly); renderLibrary(); });
  $('#tile-size').addEventListener('input', e => { prefs.tile = +e.target.value; savePrefs(); document.documentElement.style.setProperty('--tile', prefs.tile + 'px'); updateHeadTitle(); });
  $('#library-scroll').addEventListener('scroll', updateHeadTitle, { passive: true });
  $('#settings-scroll').addEventListener('scroll', updateSettingsNav, { passive: true });
  $('#btn-refresh').addEventListener('click', async () => { await loadLibrary(); toast(`${library.games.length} games found.`); });
  $('#btn-add').addEventListener('click', addMenu);
  $('#btn-folder').addEventListener('click', () => api('open_folder', {}).catch(e => toast(String(e), true)));
  $('#d-close').addEventListener('click', closeDrawer);
  $('#drawer-veil').addEventListener('click', closeDrawer);
  $('#d-play').addEventListener('click', () => drawerGame && launch(drawerGame));
  $('#d-fav').addEventListener('click', () => drawerGame && toggleFav(drawerGame));
  $('#d-folder').addEventListener('click', () => drawerGame && api('open_folder', { id: drawerGame.id }).catch(e => toast(String(e), true)));
  $('#d-remove').addEventListener('click', async () => {
    const g = drawerGame;
    if (!g) return;
    const where = g.family === 'pc' ? 'Its program and files stay where they are.'
      : g.added ? 'Its folder stays where it is.' : 'Its folder stays; Settings › Ports & Games can bring it back.';
    if (!confirm(`Remove ${g.title} from PortBox?\n\n${where} Nothing is deleted.`)) return;
    try { await api('remove_game', { id: g.id }); closeDrawer(); await loadLibrary(); toast(`Removed ${g.title} from PortBox. Nothing was deleted.`); }
    catch (e) { toast(String(e), true); }
  });
  $('#d-image').addEventListener('click', async () => {
    if (!drawerGame) return;
    try { if (await api('pick_title_image', { id: drawerGame.id })) { await loadLibrary(); toast('Title screen changed.'); } }
    catch (e) { toast(String(e), true); }
  });
  document.addEventListener('contextmenu', e => { if (!e.target.closest('input')) e.preventDefault(); });

  if (TAURI) {
    const win = TAURI.window.getCurrentWindow();
    $('#win-min').addEventListener('click', () => win.minimize());
    $('#win-max').addEventListener('click', () => win.toggleMaximize());
    $('#win-close').addEventListener('click', () => win.close());
    TAURI.event.listen('game-started', () => loadLibrary());
    TAURI.event.listen('game-exited', e => {
      const g = library.games.find(x => x.id === e.payload.id);
      const code = e.payload.code;
      if (code && code !== 0) toast(`${g ? g.title : e.payload.id} quit with code ${code} (see launcher-last-run.log beside it).`, true);
      loadLibrary();
    });
    TAURI.event.listen('tauri://drag-enter', () => $('#drop').classList.remove('hidden'));
    TAURI.event.listen('tauri://drag-leave', () => $('#drop').classList.add('hidden'));
    TAURI.event.listen('paths-dropped', e => { $('#drop').classList.add('hidden'); addPaths(e.payload); });
  } else {
    $('.winctl').classList.add('hidden');
  }
}

(async function main() {
  wire();
  const note = sessionStorage.getItem('portbox.toast');
  if (note) { sessionStorage.removeItem('portbox.toast'); setTimeout(() => toast(note), 300); }
  try { globalCfg = await api('get_global'); } catch (e) { globalCfg = {}; }
  prefs.view = null; // PortBox opens on its first tab (in the tabs' order), not where it was left
  await loadLibrary();
})();

// ------------------------------------------------------------------------------------------------ browser preview (no Tauri)
// Serving C:\agent over http and opening /PortBox/ui/index.html shows a few games of three machines, so the look can be
// checked without building the app.
async function mockApi(cmd, args) {
  const shot = (dir, t) => `../../${dir}/.local/ports/.titlescreen/${encodeURIComponent(t)}.png`;
  const m = mockApi.state ||= {
    global: JSON.parse(localStorage.getItem('portbox.mock.global') || '{}'),
    tabs: JSON.parse(localStorage.getItem('portbox.mock.tabs') || '{"order":[],"hidden":[]}'),
    games: [
      ['neogeo', 'Neo Geo', 'neogeo', 'Neo Geo', 'Metal Slug 3', '2000', 'SNK', 'Run & Gun', 'Metal Slug', 'mslug3', true],
      ['neogeo', 'Neo Geo', 'neogeo', 'Neo Geo', 'Garou - Mark of the Wolves', '1999', 'SNK', 'Fighting', 'Fatal Fury', 'garou', true],
      ['neogeo', 'Neo Geo', 'neogeo', 'Neo Geo', 'Blazing Star', '1998', 'Yumekobo', "Shoot 'em Up", '', 'blazstar', true],
      ['neogeo', 'Neo Geo', 'neogeo', 'Neo Geo', 'Neo Turf Masters', '1996', 'Nazca', 'Sports', '', 'turfmast', true],
      ['neogeo', 'Neo Geo', 'neogeo', 'Neo Geo', 'Twinkle Star Sprites', '1996', 'ADK / SNK', "Shoot 'em Up", '', 'twinspri', true],
      ['neogeo', 'Neo Geo', 'neogeo', 'Neo Geo', 'Magician Lord', '1990', 'Alpha Denshi Co.', 'Platform', '', 'maglord', true],
      ['cps', 'Capcom CPS', 'cps1', 'CPS-1', 'Final Fight', '1989', 'Capcom', "Beat 'em Up", 'Final Fight', 'ffight', false],
      ['cps', 'Capcom CPS', 'cps1', 'CPS-1', 'Street Fighter II: The World Warrior', '1991', 'Capcom', 'Fighting', 'Street Fighter', 'sf2', false],
      ['cps', 'Capcom CPS', 'cps2', 'CPS-2', 'Street Fighter Alpha 3', '1998', 'Capcom', 'Fighting', 'Street Fighter', 'sfa3', false],
      ['cps', 'Capcom CPS', 'cps2', 'CPS-2', 'Progear', '2001', 'Cave (Capcom license)', "Shoot 'em Up", 'Cave shooters', 'progear', false],
      ['cps', 'Capcom CPS', 'cps3', 'CPS-3', 'Street Fighter III 3rd Strike: Fight for the Future', '1999', 'Capcom', 'Fighting', 'Street Fighter', 'sfiii3', false],
      ['nes', 'Nintendo NES', 'nes', 'NES', 'Castlevania', '1986', 'Konami', 'Platform', 'Castlevania', '', false],
      ['nes', 'Nintendo NES', 'nes', 'NES', 'Mega Man 2', '1988', 'Capcom', 'Platform', 'Mega Man', '', false],
      ['nes', 'Nintendo NES', 'nes', 'NES', 'The Legend of Zelda', '1986', 'Nintendo', 'Action Adventure', 'The Legend of Zelda', '', false],
      ['pce', 'PC Engine', 'pce', 'PC Engine', "Bonk's Revenge", '1991', 'Red Company', 'Platform', 'Bonk', '', false],
      ['genesis', 'Sega Genesis', 'genesis', 'Genesis', 'Sonic the Hedgehog 2', '1992', 'Sega', 'Platform', 'Sonic', '', false],
      ['genesis', 'Sega Genesis', 'genesis', 'Genesis', 'Ristar', '1995', 'Sega', 'Platform', '', '', false],
      ['pc', 'PC Ports', 'pc', 'PC', 'Celeste', '2018', 'Maddy Makes Games', 'Platform', '', '', false],
    ].map(([family, family_name, board, board_name, title, year, developer, genre, series, set, pic], i) => ({
      id: family + '/' + title, folder: title, title, full_title: title, family, family_name, board, board_name, year, developer, genre, series, set,
      dir: 'C:\\ports\\' + title, image: pic ? shot('neogeorecomp', title) : null, added: false, has_settings: false, running: false,
      favorite: i % 4 === 0, play_count: i, last_played: 0, playtime_secs: i * 600,
      program: family === 'pc' ? 'D:\\Games\\' + title + '\\' + title + '.exe' : '', args: '' })),
  };
  const machines = () => {
    const ms = {};
    for (const g of m.games) {
      const x = ms[g.family] ||= { id: g.family, name: g.family_name, count: 0, boards: [], hidden: m.tabs.hidden.includes(g.family) };
      x.count++;
      if (!x.boards.some(b => b[0] === g.board)) x.boards.push([g.board, g.board_name]);
    }
    return Object.values(ms).sort((a, b) => ((m.tabs.order.indexOf(a.id) + 1 || 99) - (m.tabs.order.indexOf(b.id) + 1 || 99)) || a.name.localeCompare(b.name));
  };
  switch (cmd) {
    case 'library': return { machines: machines(), data_dir: '(browser preview)', added: [], removed: m.removed || [],
      theme: localStorage.getItem('portbox.mock.theme') || 'PortBox',
      folders: [{ path: 'C:\\agent\\neogeorecomp\\.local\\ports', found: true, counts: { neogeo: 6 } },
        { path: 'C:\\agent\\capcomcps2recomp\\.local\\ports', found: true, counts: { cps: 5 } },
        { path: 'C:\\agent\\nesrecomp\\.local\\ports', found: true, counts: { nes: 3 } }], games: m.games };
    case 'get_global': return m.global;
    case 'set_global': m.global = args.values; localStorage.setItem('portbox.mock.global', JSON.stringify(m.global)); return;
    case 'get_game_settings': return {};
    case 'set_pc_game': { const g = m.games.find(x => x.id === args.id); Object.assign(g, args.info, { full_title: args.info.title }); return; }
    case 'remove_game': { const g = m.games.find(x => x.id === args.id); m.games = m.games.filter(x => x !== g); (m.removed ||= []).push(g.dir); m.gone = (m.gone || []).concat(g); return; }
    case 'restore_game': { m.removed = m.removed.filter(d => d !== args.dir); const g = m.gone.find(x => x.dir === args.dir); if (g) m.games.push(g); return; }
    case 'remove_pc_game': m.games = m.games.filter(x => x.id !== args.id); return;
    case 'pick_exe': throw 'Preview only: programs are picked in the built app.';
    case 'export_data': throw 'Preview only: exports are made in the built app.';
    case 'import_data': throw 'Preview only: imports are made in the built app.';
    case 'detect_origin': return { machine: 'Nintendo 64', from: 'Game (USA).z64' };
    case 'set_theme': localStorage.setItem('portbox.mock.theme', args.theme); return;
    case 'set_tabs': m.tabs = { order: args.order, hidden: args.hidden }; localStorage.setItem('portbox.mock.tabs', JSON.stringify(m.tabs)); return;
    case 'toggle_favorite': { const g = m.games.find(x => x.id === args.id); g.favorite = !g.favorite; return g.favorite; }
    case 'launch': throw 'Preview only: games start from the built app.';
    case 'pick_folder': throw 'Preview only: folders are picked in the built app.';
    default: return null;
  }
}
