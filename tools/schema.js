// The settings a port reads from its settings.ini (runtime/host/app_config.c), with the port's own defaults
// (app_config_defaults, input_map_init_defaults). Global Settings and each game's settings drawer are both drawn from this.

// SDL scancodes <-> KeyboardEvent.code
const SDL_KEYS = (() => {
  const m = {};
  for (let i = 0; i < 26; i++) m['Key' + String.fromCharCode(65 + i)] = 4 + i;
  for (let i = 1; i <= 9; i++) m['Digit' + i] = 29 + i;
  m.Digit0 = 39;
  Object.assign(m, {
    Enter: 40, Escape: 41, Backspace: 42, Tab: 43, Space: 44, Minus: 45, Equal: 46, BracketLeft: 47, BracketRight: 48,
    Backslash: 49, Semicolon: 51, Quote: 52, Backquote: 53, Comma: 54, Period: 55, Slash: 56, CapsLock: 57,
    PrintScreen: 70, ScrollLock: 71, Pause: 72, Insert: 73, Home: 74, PageUp: 75, Delete: 76, End: 77, PageDown: 78,
    ArrowRight: 79, ArrowLeft: 80, ArrowDown: 81, ArrowUp: 82, NumLock: 83, NumpadDivide: 84, NumpadMultiply: 85,
    NumpadSubtract: 86, NumpadAdd: 87, NumpadEnter: 88, Numpad0: 98, NumpadDecimal: 99, IntlBackslash: 100,
    ContextMenu: 101, ControlLeft: 224, ShiftLeft: 225, AltLeft: 226, MetaLeft: 227, ControlRight: 228,
    ShiftRight: 229, AltRight: 230, MetaRight: 231,
  });
  for (let i = 1; i <= 12; i++) m['F' + i] = 57 + i;
  for (let i = 1; i <= 9; i++) m['Numpad' + i] = 88 + i;
  return m;
})();
const SDL_KEY_NAMES = (() => {
  const pretty = { Enter: 'Enter', Escape: 'Esc', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→', Space: 'Space',
    NumpadEnter: 'Keypad Enter', Backquote: '`', Minus: '-', Equal: '=', Comma: ',', Period: '.', Slash: '/',
    Semicolon: ';', Quote: "'", BracketLeft: '[', BracketRight: ']', Backslash: '\\' };
  const n = {};
  // (the Model 2, Type X and Global VR ports take mouse buttons as keys: 1000 and the button's SDL number)
  Object.assign(n, { 1001: 'Left mouse', 1002: 'Middle mouse', 1003: 'Right mouse', 1004: 'Mouse 4', 1005: 'Mouse 5' });
  for (const [code, sc] of Object.entries(SDL_KEYS)) {
    n[sc] = pretty[code] || code.replace(/^Key/, '').replace(/^Digit/, '').replace(/^Numpad/, 'Keypad ')
      .replace(/Left$/, ' (L)').replace(/Right$/, ' (R)');
  }
  return n;
})();
function keyName(v) {
  if (String(v).includes(',')) return String(v).split(',').map(keyName).filter(k => k !== 'None').join(' / ') || 'None';
  const n = parseInt(v, 10);
  if (!n) return 'None';
  return SDL_KEY_NAMES[n] || 'Key ' + n;
}

// The same names every port's in-game menu shows (in capitals there). SDL_GameControllerButton numbers (Xbox names) and the W3C standard gamepad's button indices that match them. Both are
// positions: the ports set SDL_HINT_GAMECONTROLLER_USE_BUTTON_LABELS to 0, so on a Nintendo controller button 0 is the
// bottom button (printed B) there as here.
const PAD_BUTTONS = [
  ['0', 'A'], ['1', 'B'], ['2', 'X'], ['3', 'Y'], ['4', 'Back'], ['5', 'Guide'], ['6', 'Start'],
  ['7', 'L3'], ['8', 'R3'], ['9', 'LB'], ['10', 'RB'],
  ['11', 'D-pad Up'], ['12', 'D-pad Down'], ['13', 'D-pad Left'], ['14', 'D-pad Right'], ['15', 'Misc'],
  ['16', 'Paddle 1'], ['17', 'Paddle 2'], ['18', 'Paddle 3'], ['19', 'Paddle 4'], ['20', 'Touchpad'],
];
const STD_TO_SDL = { 0: 'button:0', 1: 'button:1', 2: 'button:2', 3: 'button:3', 4: 'button:9', 5: 'button:10',
  6: 'axis:4:+', 7: 'axis:5:+', 8: 'button:4', 9: 'button:6', 10: 'button:7', 11: 'button:8', 12: 'button:11',
  13: 'button:12', 14: 'button:13', 15: 'button:14', 16: 'button:5' };
const PAD_BINDS = [['none', 'None']]
  .concat(PAD_BUTTONS.map(([n, l]) => ['button:' + n, l]))
  .concat([['axis:4:+', 'LT'], ['axis:5:+', 'RT'], ['axis:0:-', 'LS Left'], ['axis:0:+', 'LS Right'],
    ['axis:1:-', 'LS Up'], ['axis:1:+', 'LS Down'], ['axis:2:-', 'RS Left'], ['axis:2:+', 'RS Right'],
    ['axis:3:-', 'RS Up'], ['axis:3:+', 'RS Down']]);
// Hotkey buttons: a button number, none, or the Genesis ports' original shortcut.
const SHORTCUT_BUTTONS = [['none', 'None'], ['original', 'Original shortcut']].concat(PAD_BUTTONS);

const onOff = { type: 'toggle' };
const BUTTON_LABEL = { AB: 'A + B', CD: 'C + D', BC: 'B + C', ABC: 'A + B + C', B1: 'Button 1', B2: 'Button 2', B3: 'Button 3',
  B4: 'Button 4', B5: 'Button 5', B6: 'Button 6', X1: 'Combo 1', X2: 'Combo 2', X3: 'Combo 3', X4: 'Combo 4' };
// Turning the picture, where a platform's runner can (RH_MENU_ROTATE in its display_features). Not for every game at once.
const ROTATE = { s: 'video', k: 'rotate', label: 'Rotate', hint: 'Turns the picture as MAME\'s Rotate does, for a monitor on its side; on top of a vertical game\'s own turn. Best set per game', type: 'select', def: '0',
  opts: [['0', 'None'], ['1', 'Clockwise'], ['2', 'Upside down'], ['3', 'Counter-clockwise']] };

// Each machine's controls, as its runtime/host/input_map.c has them (keys: SDL scancodes; pads: SDL controller binds).
const CPS_BUTTONS = ['B1', 'B2', 'B3', 'B4', 'B5', 'B6', 'Start', 'Coin', 'Up', 'Down', 'Left', 'Right'];
const CPS_KEYS = [
  [22, 7, 9, 8, 21, 23, 40, 34, 82, 81, 80, 79],
  [95, 97, 89, 91, 98, 99, 88, 35, 96, 90, 92, 94],
  [24, 18, 17, 0, 0, 0, 32, 36, 12, 14, 13, 15],
  [6, 27, 38, 0, 0, 0, 33, 37, 10, 5, 25, 11],
];
const CPS_PAD = ['button:0', 'button:1', 'button:2', 'button:3', 'button:9', 'button:10', 'button:6', 'button:4',
  'button:11', 'button:12', 'button:13', 'button:14'];
// ids: how settings.ini spells a button where that is not its own name: the NES, SNES and Neo Geo ports keep B1, B2, Coin...
// (rh_config.c control_names) and only still read A, B, Select... (rh_config_alias; src/machines.rs old_buttons has the same list).
const MACHINES = {
  neogeo: {
    buttons: ['A', 'B', 'C', 'D', 'Start', 'Select', 'Up', 'Down', 'Left', 'Right', 'AB', 'CD', 'BC', 'ABC'],
    ids: { A: 'B1', B: 'B2', C: 'B3', D: 'B4', Select: 'Coin', AB: 'X1', CD: 'X2', BC: 'X3', ABC: 'X4' },
    rapid: ['A', 'B', 'C', 'D'], players: 2,
    keys: [[22, 7, 9, 10, 40, 34, 82, 81, 80, 79, 0, 0, 0, 0], [95, 97, 89, 91, 88, 35, 96, 90, 92, 94, 0, 0, 0, 0]],
    pad: ['button:2', 'button:0', 'button:3', 'button:1', 'button:6', 'button:4', 'button:11', 'button:12', 'button:13',
      'button:14', 'none', 'none', 'none', 'none'],
    moreRows: { display: [ROTATE] },
    extra: [{ id: 'options', title: 'Neo Geo Options', rows: [
      { s: 'dips', k: 'region', label: 'Console region', hint: 'Language, and in some games blood and rules', type: 'select', def: '0',
        opts: [['0', 'Japan'], ['1', 'USA'], ['2', 'Europe']] },
      { s: 'dips', k: 'system', label: 'System', hint: 'Arcade has coins and credits: Select inserts a coin. Cartridge games only', type: 'select', def: '0',
        opts: [['0', 'Home (AES)'], ['1', 'Arcade (MVS)']] },
      { s: 'video', k: 'full_width', label: 'Picture width', hint: 'Columns shown; 288 is for games that leave bars at the sides', type: 'select', def: '0',
        opts: [['0', '304, as a monitor'], ['1', '320, all'], ['2', '288, no edges']] },
    ] }],
  },
  nes: {
    buttons: ['A', 'B', 'Select', 'Start', 'Up', 'Down', 'Left', 'Right'], rapid: ['A', 'B'], players: 2,
    ids: { A: 'B1', B: 'B2', Select: 'Coin' },
    defs: { 'rewind.enabled': '1' }, // (on at its first start: nes_runner.c; snes_runner.c does the same)
    keys: [[7, 22, 229, 40, 82, 81, 80, 79], [97, 95, 87, 88, 96, 90, 92, 94]],
    pad: ['button:1', 'button:0', 'button:4', 'button:6', 'button:11', 'button:12', 'button:13', 'button:14'],
    // The pad's own words for its buttons (the ports' menus use them): A the east one, B the south one, Select.
    padNames: { '0': 'B', '1': 'A', '2': 'Y', '3': 'X', '4': 'Select' },
    extra: [{ id: 'options', title: 'NES Options', rows: [
      { s: 'console', k: 'less_slowdown', label: 'Less slowdown', hint: 'More processor time a frame (MMC1, UxROM, MMC3); not the console\'s timing', ...onOff, def: '0' },
      { s: 'console', k: 'show_overscan', label: 'Show overscan', hint: 'All 240 lines; off shows the 224 a television shows', ...onOff, def: '0' },
    ] }],
  },
  // snesrecomp's drag-and-drop ports (runner/port/: input_map.c, app_config.c).
  snes: {
    buttons: ['A', 'B', 'X', 'Y', 'L', 'R', 'Select', 'Start', 'Up', 'Down', 'Left', 'Right'], rapid: ['A', 'B', 'X', 'Y'], players: 2,
    ids: { A: 'B1', B: 'B2', X: 'B3', Y: 'B4', L: 'B5', R: 'B6', Select: 'Coin' },
    defs: { 'rewind.enabled': '1' },
    keys: [[7, 22, 26, 4, 20, 8, 229, 40, 82, 81, 80, 79], [91, 89, 97, 95, 84, 85, 87, 88, 96, 90, 92, 94]],
    pad: ['button:1', 'button:0', 'button:3', 'button:2', 'button:9', 'button:10', 'button:4', 'button:6', 'button:11',
      'button:12', 'button:13', 'button:14'],
    // The SNES pad mirrors Xbox's letters: A right, B bottom, X top, Y left; its shoulders are L and R.
    padNames: { '0': 'B', '1': 'A', '2': 'Y', '3': 'X', '4': 'Select', '9': 'L', '10': 'R' },
    extra: [{ id: 'options', title: 'SNES Options', rows: [
      { s: 'console', k: 'no_sprite_limit', label: 'Lift the sprite limit', hint: 'Draws every sprite on a line; not the console\'s own 32 per line', ...onOff, def: '0' },
      { s: 'console', k: 'widescreen', label: 'Widescreen', hint: 'Super Mario All-Stars and Super Mario World only; other games ignore it', type: 'select', def: 'off',
        opts: [['off', 'Off'], ['16:10', '16:10'], ['16:9', '16:9'], ['21:9', '21:9']] },
      { s: 'console', k: 'widescreen_enemies', label: 'Widescreen enemies', hint: 'Enemies act in the whole wide view; off plays as in 4:3', ...onOff, def: '1' },
      { s: 'console', k: 'widescreen_hud_edges', label: 'Widescreen status bar at the edges', hint: 'Off leaves it in the middle', ...onOff, def: '1' },
      { s: 'console', k: 'widescreen_autoscroll_43', label: '4:3 autoscroll', hint: 'Super Mario World: levels that scroll by themselves keep the player to the 4:3 picture', ...onOff, def: '0' },
      { s: 'console', k: 'coop', label: 'Two players at once', hint: 'Super Mario Bros., The Lost Levels, Super Mario Bros. 3 and Super Mario World only', ...onOff, def: '0' },
      { s: 'console', k: 'coop_bubbles', label: 'Co-op: bubbles', hint: 'A player left behind floats back in a bubble', ...onOff, def: '1' },
      { s: 'console', k: 'coop_collide', label: 'Co-op: brothers collide', hint: 'They bounce off and carry each other', ...onOff, def: '0' },
      { s: 'console', k: 'coop_double_items', label: 'Co-op: double items', hint: 'A block\'s power-up comes twice', ...onOff, def: '0' },
      { s: 'console', k: 'mario_colours', label: 'Mario\'s colours', hint: 'Super Mario All-Stars: his outfit in Super Mario Bros. and The Lost Levels', type: 'select', def: 'Original',
        opts: [['Original', 'Original'], ['Classic NES', 'Classic NES'], ['Fire', 'Fire'], ['Ice', 'Ice'], ['Shadow', 'Shadow'], ['Gold', 'Gold'], ['Forest', 'Forest'], ['Ocean', 'Ocean']] },
      { s: 'console', k: 'luigi_colours', label: 'Luigi\'s colours', hint: 'Super Mario All-Stars: his outfit in Super Mario Bros. and The Lost Levels', type: 'select', def: 'Original',
        opts: [['Original', 'Original'], ['Classic NES', 'Classic NES'], ['Fire', 'Fire'], ['Ice', 'Ice'], ['Shadow', 'Shadow'], ['Gold', 'Gold'], ['Forest', 'Forest'], ['Ocean', 'Ocean']] },
      { s: 'console', k: 'nes_brick_bounce', label: 'NES brick bounce', hint: 'Super Mario Bros. and The Lost Levels: breaking a brick from below sends you back down', ...onOff, def: '0' },
      { s: 'console', k: 'smb2_character_switch', label: 'Character switch', hint: 'Super Mario Bros. 2: L and R change the character in a level', ...onOff, def: '0' },
      { s: 'console', k: 'all_stars_luigi', label: 'All-Stars Luigi', hint: 'Super Mario World: Luigi\'s own sprites; needs the Separated Player Sprites patch (.bps) in the port\'s patches folder', ...onOff, def: '0' },
      { s: 'console', k: 'music_volume', label: 'Music volume', hint: 'Super Mario All-Stars and Super Mario World: the music by itself, on top of Volume', type: 'range', min: 0, max: 100, step: 10, unit: '%', def: '100' },
      { s: 'console', k: 'effects_volume', label: 'Effects volume', hint: 'Super Mario All-Stars and Super Mario World: the sound effects by themselves, on top of Volume', type: 'range', min: 0, max: 100, step: 10, unit: '%', def: '100' },
    ] }],
  },
  // segagenesisrecomp-fork's ports (runner/: input_map.c, app_config.c): twelve logical buttons (the 3-button core plus
  // X/Y/Z/Mode). Its menu names the pad's buttons as every port does (PAD_BUTTONS), so it needs no padNames.
  genesis: {
    buttons: ['Up', 'Down', 'Left', 'Right', 'A', 'B', 'C', 'Start', 'X', 'Y', 'Z', 'Mode'],
    rapid: ['A', 'B', 'C', 'X', 'Y', 'Z'], players: 2,
    defs: { 'rewind.enabled': '1', 'rewind.depth': '60', 'rewind.interval': '6', 'video.window_scale': '2', 'video.perf_overlay_position': '1' },
    keys: [[82, 81, 80, 79, 29, 27, 6, 40, 4, 22, 7, 42], [12, 14, 13, 15, 17, 16, 54, 229, 24, 18, 19, 56]],
    pad: ['button:11', 'button:12', 'button:13', 'button:14', 'button:1', 'button:0', 'button:2', 'button:6',
      'button:3', 'button:9', 'button:10', 'button:4'],
    extra: [],
  },
  cps: {
    buttons: CPS_BUTTONS, rapid: ['B1', 'B2', 'B3', 'B4', 'B5', 'B6'], players: 4, keys: CPS_KEYS, pad: CPS_PAD,
    playersBy: { cps3: 2 },
    extra: [
      { id: 'cps1', title: 'CPS-1 Board', scope: 'cps1', rows: [
        ROTATE,
        { s: 'video', k: 'widescreen', label: 'Widescreen (16:9)', hint: 'Street Fighter II fights and Strider\'s stages shown in 16:9, played as on the board; other games ignore it', ...onOff, def: '0' },
      ] },
      { id: 'cps2', title: 'CPS-2 Board', scope: 'cps2', rows: [
        ROTATE,
        { s: 'video', k: 'widescreen', label: 'Widescreen (16:9)', hint: 'CPS-2 fighting games: fights shown in 16:9, played as on the board; other games ignore it', ...onOff, def: '0' },
        { s: 'board', k: 'fast_timing', label: 'Less slowdown', hint: 'Off is the arcade board\'s speed, slowdown included', ...onOff, def: '0' },
        { s: 'board', k: 'no_spinners', label: 'No spinners', hint: 'Eco Fighters only', ...onOff, def: '0' },
      ] },
      { id: 'cps3', title: 'CPS-3 Board', scope: 'cps3', rows: [
        ROTATE,
        { s: 'video', k: 'widescreen', label: 'Widescreen (16:9)', hint: 'Street Fighter III: made for it; JoJo, Red Earth: backgrounds only, scenes drawn for 4:3 show bars', ...onOff, def: '0' },
        { s: 'board', k: 'fast_timing', label: 'Less slowdown', hint: 'Off is the arcade board\'s speed, slowdown included', ...onOff, def: '0' },
        { s: 'board', k: 'region', label: 'Region', hint: 'The game\'s language follows it', type: 'select', def: '0',
          opts: [['0', 'The set\'s own'], ['1', 'Japan'], ['2', 'Asia'], ['3', 'Euro'], ['4', 'USA'], ['5', 'Hispanic']] },
      ] },
    ],
  },
};
// PC Engine (pcenginerecomp): its own host and settings.ini. Keys: [input.pN] key.<action> / pad.<action> as lists of
// SDL scancodes / SDL gamepad buttons ("none"); hotkeys and states in [controller.states], as every other runner has them.
// From its runtime/src/host_config.cpp and desktop_input.cpp.
const PCE_ACTIONS = [['i', 'I'], ['ii', 'II'], ['select', 'Select'], ['run', 'Run'], ['up', 'Up'], ['right', 'Right'],
  ['down', 'Down'], ['left', 'Left'], ['iii', 'III (6-button pad)'], ['iv', 'IV'], ['v', 'V'], ['vi', 'VI']];
const PCE_KEYS_P1 = ['29', '27', '225,229', '40', '82', '79', '81', '80', '4', '22', '7', '9'];
const PCE_PAD_P1 = ['0', '1', '4', '6', '11', '14', '12', '13', '2', '3', '9', '10'];
const SHADER_KEYS = ['shader', 'shader_scanline', 'shader_mask', 'shader_grid', 'shader_vignette', 'shader_brightness', 'shader_saturation', 'softness', 'persistence'];
const PCE_PAD_OPTS = [['none', 'None']].concat(PAD_BUTTONS);
MACHINES.pce = {
  buttons: [], rapid: [], players: 5, keys: [], pad: [],
  // The Global settings that mean the same in its ports (src/machines.rs shared_keys has the same list).
  shared: ['video.fullscreen', 'video.window_scale', 'video.pacing_mode', 'video.perf_overlay',
    'video.perf_overlay_position', ...SHADER_KEYS.map(k => 'video.' + k), 'audio.enabled', 'audio.volume', 'menu.opacity', 'menu.mouse_hide',
    // [controller.states], as every other runner has it; pause and overlay are its own two hotkeys (moreRows).
    ...['enabled', 'activation', 'load_hold', 'menu_key', 'menu', 'save_key', 'save', 'load_key', 'load', 'states_key', 'states',
      'rewind_key', 'rewind', 'ff_key', 'ff', 'fullscreen_key', 'fullscreen', 'pause_key', 'pause', 'overlay_key', 'overlay']
      .map(k => 'controller.states.' + k)],
  // Rows a Global category gets on this machine's pages: its two hotkeys the other machines do not have.
  moreRows: { hotkeys: [{ divider: true }, ...hotkey('pause', 'Pause', 44, 'none'), { divider: true },
    ...hotkey('overlay', 'Performance overlay', 67, 'none')] },
  playerRows: n => {
    const s = 'input.p' + n;
    return [
      { s, k: 'gamepad', label: 'Controller', hint: 'Which one (the first is 0)', type: 'select', def: n === 1 ? '0' : '-1',
        opts: [['-1', 'None']].concat([0, 1, 2, 3, 4].map(i => [String(i), 'Controller ' + (i + 1)])) },
      { s, k: 'deadzone', label: 'Stick deadzone', type: 'range', min: 0, max: 32767, step: 500, def: '16000' },
      { heading: 'Keyboard' },
      ...PCE_ACTIONS.map(([a, l], i) => ({ s, k: 'key.' + a, label: l, type: 'key', none: 'none', def: n === 1 ? PCE_KEYS_P1[i] : 'none',
        pad: { s, k: 'pad.' + a, type: 'padnum' } })),
      { heading: 'Controller' },
      ...PCE_ACTIONS.map(([a, l], i) => ({ s, k: 'pad.' + a, label: l, type: 'padnum', none: 'none', def: n === 1 ? PCE_PAD_P1[i] : 'none' })),
    ];
  },
  extra: [
    { id: 'pce-display', title: 'PC Engine Display & Menu', rows: [
      { s: 'video', k: 'display_mode', label: 'Aspect ratio', type: 'select', def: '0',
        opts: [['0', 'Integer scaling'], ['1', 'Square pixels'], ['2', '4:3'], ['3', '16:9']] },
      { s: 'menu', k: 'game_dimming', label: 'Game dimming behind the menu', type: 'range', min: 0, max: 100, step: 1, unit: '%', def: '60' },
      { s: 'rapid_fire', k: 'presses_per_second', label: 'Rapid fire rate', type: 'range', min: 1, max: 30, step: 1, unit: ' /s', def: '10' },
      { s: 'rewind', k: 'enabled', label: 'Rewind on', hint: 'F8 opens it', ...onOff, def: '1' },
    ] },
  ],
};

// PC Ports: any program; its settings are its own, so none of PortBox's reach it.
MACHINES.pc = { buttons: [], rapid: [], players: 0, keys: [], pad: [], extra: [], shared: [] };

// The Global categories as a machine takes them (some machines take only the settings that mean the same there).
// defs: where a machine's ports start with another value than most.
// scope: where the keys live in global.ini — '' for the global layer, the family for that machine's platform layer.
function commonFor(family, scope = '') {
  const { shared, moreRows, defs = {} } = machineDef(family);
  const own = r => r.s && defs[r.s + '.' + r.k] !== undefined ? { ...r, def: defs[r.s + '.' + r.k] } : r;
  return COMMON.map(c => ({ ...c, scope, rows: (shared ? c.rows.filter(r => !r.s || shared.includes(r.s + '.' + r.k)) : c.rows).map(own)
    .concat((moreRows && moreRows[c.id]) || []) }))
    .filter(c => c.rows.some(r => r.s));
}

// Every other arcade platform: one runner (rh_config.c), with the same controls under the same names. A game may start with a
// layout of its own (the Type X ports do); its port keeps that one, being no default here.
const ARCADE_BUTTONS = [...CPS_BUTTONS, 'Test', 'Service', 'X1', 'X2', 'X3', 'X4'];
const GENERIC_MACHINE = {
  buttons: ARCADE_BUTTONS, rapid: ['B1', 'B2', 'B3', 'B4', 'B5', 'B6'], players: 4,
  keys: CPS_KEYS.map((k, i) => k.concat(i ? [0, 0] : [73, 74], [0, 0, 0, 0])), pad: CPS_PAD.concat(Array(6).fill('none')),
  moreRows: { display: [ROTATE] }, extra: [],
};
// Those whose runner starts in a smaller window than the others.
const SMALL = { ...GENERIC_MACHINE, defs: { 'video.window_scale': '2' } };
Object.assign(MACHINES, { cv1000: SMALL, atomiswave: SMALL, globalvr: { ...SMALL, defs: { ...SMALL.defs, 'input.deadzone': '12' } }, typex: SMALL,
  model2: { ...SMALL, moreRows: undefined } }); // (its picture is not turned)
function machineDef(family) { return MACHINES[family] || GENERIC_MACHINE; }

const buttonId = (def, b) => (def.ids && def.ids[b]) || b;
function playerRows(def, n) {
  const s = 'input.p' + n;
  const pad = def.pad;
  const rows = [
    { s, k: 'device', label: 'Input device', type: 'select', def: '3',
      opts: [['0', 'None'], ['1', 'Keyboard'], ['2', 'Controller'], ['3', 'Both']] },
    { s, k: 'deadzone', label: 'Stick deadzone', type: 'range', min: 0, max: 90, step: 1, unit: '%', def: (def.defs && def.defs['input.deadzone']) || '25' },
    { heading: 'Keyboard' },
  ];
  def.buttons.forEach((b, i) => rows.push({ s, k: 'key.' + buttonId(def, b), label: BUTTON_LABEL[b] || b, type: 'key', def: String((def.keys[n - 1] || [])[i] || 0),
    pad: { s, k: 'pad.' + buttonId(def, b), type: 'padbind' } }));
  rows.push({ heading: 'Controller' });
  def.buttons.forEach((b, i) => rows.push({ s, k: 'pad.' + buttonId(def, b), label: BUTTON_LABEL[b] || b, type: 'padbind', def: pad[i] || 'none' }));
  if (def.rapid.length) {
    rows.push({ heading: 'Rapid fire' });
    def.rapid.forEach(b => rows.push({ s, k: 'rapid.' + buttonId(def, b), label: 'Rapid fire on ' + (BUTTON_LABEL[b] || b), ...onOff, def: '0' }));
  }
  return rows;
}

function hotkey(id, label, keyDef, btnDef) {
  return [
    { s: 'controller.states', k: id + '_key', label: label + ' — key', type: 'key', def: String(keyDef),
      pad: { s: 'controller.states', k: id, type: 'shortcut' } },
    { s: 'controller.states', k: id, label: label + ' — controller', type: 'shortcut', def: btnDef },
  ];
}

// Settings every machine's ports share (stored unscoped in global.ini).
const COMMON = [
  { id: 'display', title: 'Display', rows: [
    { s: 'video', k: 'fullscreen', label: 'Screen mode', type: 'select', def: '0',
      opts: [['0', 'Windowed'], ['1', 'Borderless fullscreen'], ['2', 'Exclusive fullscreen']] },
    { s: 'video', k: 'window_scale', label: 'Window scale', type: 'range', min: 1, max: 8, step: 1, unit: '×', def: '3' },
    { s: 'video', k: 'aspect', label: 'Aspect ratio', type: 'select', def: '0', opts: [['0', 'Original'], ['1', 'Square pixels']] },
    { s: 'video', k: 'integer_scale', label: 'Integer scaling', ...onOff, def: '0' },
    { s: 'video', k: 'pacing_mode', label: 'Frame pacing', type: 'select', def: 'vrr',
      opts: [['vrr', 'VRR (G-Sync / FreeSync)'], ['vsync', 'VSync (locked to display)'], ['timer', 'Timer (no vsync)']] },
    { s: 'video', k: 'perf_overlay', label: 'Performance overlay', hint: 'F10 in the game', ...onOff, def: '0' },
    { s: 'video', k: 'perf_overlay_position', label: 'Overlay position', type: 'select', def: '0',
      opts: [['0', 'Top left'], ['1', 'Top right'], ['2', 'Bottom left'], ['3', 'Bottom right']] },
  ] },
  // (its own page in the ports' menu too: rh_menu.cpp Graphics > Shader)
  { id: 'shader', title: 'Shader', rows: [
    { s: 'video', k: 'shader', label: 'Shader', hint: 'A look for the picture', type: 'select', def: '0',
      opts: [['0', 'Off'], ['1', 'Sharp'], ['2', 'CRT'], ['3', 'Smooth'], ['4', 'LCD'], ['5', 'Monochrome'], ['6', 'CRT with mask']] },
    { s: 'video', k: 'shader_scanline', label: 'Scanlines', hint: 'How dark the lines between the picture\'s lines are', type: 'range', min: 0, max: 100, step: 2, unit: '%', def: '24' },
    { s: 'video', k: 'shader_mask', label: 'Mask', hint: 'The strength of the CRT\'s phosphor mask', type: 'range', min: 0, max: 100, step: 2, unit: '%', def: '22' },
    { s: 'video', k: 'shader_grid', label: 'Grid', hint: 'The strength of the LCD\'s grid', type: 'range', min: 0, max: 100, step: 2, unit: '%', def: '26' },
    { s: 'video', k: 'shader_vignette', label: 'Vignette', hint: 'How much the corners darken', type: 'range', min: 0, max: 100, step: 2, unit: '%', def: '8' },
    { s: 'video', k: 'shader_brightness', label: 'Brightness', type: 'range', min: 50, max: 200, step: 5, unit: '%', def: '100' },
    { s: 'video', k: 'shader_saturation', label: 'Saturation', type: 'range', min: 0, max: 200, step: 5, unit: '%', def: '100' },
    { s: 'video', k: 'softness', label: 'Softness', hint: 'A slight blur of the picture', type: 'range', min: 0, max: 100, step: 5, unit: '%', def: '0' },
    { s: 'video', k: 'persistence', label: 'Persistence', hint: 'How long the last frames glow on', type: 'range', min: 0, max: 100, step: 5, unit: '%', def: '0' },
  ] },
  { id: 'audio', title: 'Audio', rows: [
    { s: 'audio', k: 'enabled', label: 'Sound', ...onOff, def: '1' },
    { s: 'audio', k: 'volume', label: 'Volume', type: 'range', min: 0, max: 100, step: 1, unit: '%', def: '100' },
    { s: 'audio', k: 'latency_ms', label: 'Audio latency', hint: 'Sound kept buffered', type: 'range', min: 20, max: 250, step: 1, unit: ' ms', def: '48' },
  ] },
  { id: 'hotkeys', title: 'Hotkeys & States', rows: [
    { s: 'controller.states', k: 'enabled', label: 'Controller state shortcuts', ...onOff, def: '1' },
    { s: 'controller.states', k: 'activation', label: 'Save / load buttons', type: 'select', def: 'direct',
      opts: [['direct', 'Use the slot'], ['selector', 'Open browser']] },
    { s: 'controller.states', k: 'load_hold', label: 'Hold to load', hint: '0 loads at once', type: 'range', min: 0, max: 10, step: 0.25, unit: ' s', def: '1.50', decimals: 2 },
    { divider: true },
    ...hotkey('menu', 'Esc menu', 41, '5'),
    { divider: true },
    ...hotkey('save', 'Save state', 0, 'original'),
    { divider: true },
    ...hotkey('load', 'Load state', 0, 'original'),
    { divider: true },
    ...hotkey('states', 'State browser', 64, 'original'),
    { divider: true },
    ...hotkey('rewind', 'Rewind', 65, 'original'),
    { divider: true },
    ...hotkey('ff', 'Fast forward', 43, 'original'),
    { divider: true },
    ...hotkey('fullscreen', 'Fullscreen', 68, 'none'),
  ] },
  // (the defaults of the runner most ports share, rh_config.c)
  { id: 'rewind', title: 'Rewind', rows: [
    { s: 'rewind', k: 'enabled', label: 'Rewind on', hint: 'F8 opens it', ...onOff, def: '0' },
    { s: 'rewind', k: 'depth', label: 'Snapshots kept', type: 'range', min: 4, max: 240, step: 1, def: '10' },
    { s: 'rewind', k: 'interval', label: 'Snapshot interval', type: 'range', min: 1, max: 300, step: 1, unit: ' frames', def: '60' },
  ] },
  { id: 'menu', title: 'In-Game Menu & Cheats', rows: [
    { s: 'menu', k: 'dim', label: 'Game dimming behind the menu', type: 'range', min: 0, max: 100, step: 1, unit: '%', def: '60' },
    { s: 'menu', k: 'opacity', label: 'Menu opacity', type: 'range', min: 30, max: 100, step: 1, unit: '%', def: '75' },
    { s: 'menu', k: 'mouse_hide', label: 'Hide mouse in fullscreen after', type: 'range', min: 1, max: 10, step: 1, unit: ' s', def: '8' },
    { s: 'menu', k: 'cheats', label: 'Cheats on', ...onOff, def: '0' },
  ] },
];

// A machine's own categories. Each has a scope: the machine family ("cps") or one board of it ("cps2"); in global.ini its
// keys live under "[scope/section]". sub: the game's board, to show only what applies to it (none: all, for Global Settings).
function machineCategories(family, sub) {
  const def = machineDef(family);
  const cats = [];
  const players = (sub && def.playersBy && def.playersBy[sub]) || def.players;
  for (let n = 1; n <= players; n++)
    cats.push({ id: 'p' + n, title: 'Controls — Player ' + n, scope: family, rows: def.playerRows ? def.playerRows(n) : playerRows(def, n) });
  if (def.rapid.length) cats.push({ id: 'rapid', title: 'Rapid Fire', scope: family, rows: def.rapid.map(b => (
    { s: 'rapid_fire', k: buttonId(def, b), label: (BUTTON_LABEL[b] || 'Button ' + b) + ' rate', type: 'range', min: 1, max: 30, step: 1, unit: ' /s', def: '10' })) });
  for (const x of def.extra) if (!sub || !x.scope || x.scope === sub) cats.push({ ...x, scope: x.scope || family });
  return cats;
}

// A machine's padNames: the console's own words for its controller buttons, so a NES port's A (the pad's east
// button) reads "A" on that machine's pages instead of its Xbox name "B". Display only: the stored bind never changes.
function padBindLabel(v, names) {
  const o = PAD_BINDS.find(o => o[0] === v);
  if (!o) return v;
  if (names && typeof v === 'string' && v.startsWith('button:')) {
    const n = names[v.slice(7)];
    if (n) return n;
  }
  return o[1];
}

// Show a stored value as the control shows it. names: the machine's padNames, when the row is for one machine.
function displayValue(row, v, names) {
  if (v === undefined || v === null || v === '') v = row.def;
  switch (row.type) {
    case 'toggle': return v !== '0' ? 'On' : 'Off';
    case 'select': { const o = row.opts.find(o => o[0] === String(v)); return o ? o[1] : v; }
    case 'key': return keyName(v);
    case 'padbind': return padBindLabel(v, names);
    case 'padnum': { const opts = row.none === '-1' ? [['-1', 'None']].concat(PAD_BUTTONS) : PCE_PAD_OPTS;
      const o = opts.find(o => o[0] === String(v)); return o ? o[1] : v; }
    case 'shortcut': { const o = SHORTCUT_BUTTONS.find(o => o[0] === v); return o ? o[1] : v; }
    case 'range': return (row.decimals ? Number(v).toFixed(row.decimals) : v) + (row.unit || '');
    default: return v;
  }
}
