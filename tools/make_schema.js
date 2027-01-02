// Writes assets/schema.json (what the program is built with) from tools/schema.js (every machine's settings and defaults).
//   node tools/make_schema.js
const fs = require('fs'), path = require('path');
const src = fs.readFileSync(path.join(__dirname, 'schema.js'), 'utf8');
const out = (new Function(src + `
const families = ['neogeo', 'nes', 'snes', 'genesis', 'cps', 'pce', 'typex', 'cv1000', 'model2', 'atomiswave', 'globalvr', '_generic'];
const row = r => {
  const q = { ...r };
  if (q.def !== undefined) q.def = String(q.def);
  if (q.type === 'padnum') q.opts = r.none === '-1' ? [['-1', 'None']].concat(PAD_BUTTONS) : PCE_PAD_OPTS;
  return q;
};
const cat = c => ({ id: c.id, title: c.title, scope: c.scope || '', rows: c.rows.map(row) });
const o = { families: {}, keyNames: SDL_KEY_NAMES, padBinds: PAD_BINDS, shortcuts: SHORTCUT_BUTTONS, common: COMMON.map(cat) };
for (const f of families) {
  const boards = f === 'cps' ? ['cps1', 'cps2', 'cps3'] : [f];
  o.families[f] = { padNames: machineDef(f).padNames || {}, common: commonFor(f, f).map(cat), own: machineCategories(f, null).map(cat),
    boards: Object.fromEntries(boards.map(b => [b, machineCategories(f, b).map(cat)])) };
}
return o;`))();
fs.writeFileSync(path.join(__dirname, '..', 'assets', 'schema.json'), JSON.stringify(out));
