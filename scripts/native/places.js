// Writes native/tests/states/places.json: where the web interface puts each thing, read in Chromium.
// node scripts/native/places.js (with playwright in NODE_PATH)
const { chromium } = require('playwright');
const fs = require('fs'), path = require('path');
const root = path.resolve(__dirname, '../..'), ui = root + '/ui';
const types = { '.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html', '.png': 'image/png', '.woff2': 'font/woff2' };
const merge = (a, b) => { for (const k in b) a[k] = b[k] && typeof b[k] === 'object' && !Array.isArray(b[k]) ? merge(a[k] || {}, b[k]) : b[k]; return a; };
const vertical = { settings: { tabLayout: 'vertical' } };
const CASES = {
  'at the top': { width: 1280, height: 300, scale: 1, changes: {} },
  'at the top, 150 %': { width: 1280, height: 300, scale: 1.5, changes: {} },
  'on the side': { width: 1280, height: 560, scale: 1, changes: vertical },
  'on the side, 125 %': { width: 1280, height: 560, scale: 1.25, changes: vertical },
  'on the side, small': { width: 1280, height: 560, scale: 1, changes: { settings: { tabLayout: 'vertical', sidebarCollapsed: true } } },
  'narrow': { width: 860, height: 300, scale: 1, changes: {} },
  'narrow, on the side': { width: 760, height: 560, scale: 1, changes: vertical },
  'not encrypted, Mullvad': { width: 1100, height: 300, scale: 1, changes: { page: { connection: 'insecure', url: 'http://www.meteo.example.fr/x', zoom: 100, blocked: 0 }, settings: { mullvad: true }, proxy: 'connected', window: { veil: 'window' } } },
};
(async () => {
  const out = {};
  for (const [name, c] of Object.entries(CASES)) {
    const state = merge(JSON.parse(fs.readFileSync(root + '/native/tests/states/pages.json')), JSON.parse(JSON.stringify(c.changes)));
    // The scale of the screen, as on a real one: the one of a page is only a picture made larger.
    const browser = await chromium.launch({ args: ['--no-sandbox', `--force-device-scale-factor=${c.scale}`, `--window-size=${c.width},${c.height}`] });
    const page = await browser.newPage({ viewport: null });
    page.on('pageerror', e => console.log('ERR', e.message));
    await page.route('**/*', r => { const f = path.join(ui, new URL(r.request().url()).pathname); fs.existsSync(f) ? r.fulfill({ body: fs.readFileSync(f), contentType: types[path.extname(f)] }) : r.fulfill({ status: 404 }); });
    await page.addInitScript(state => { const l = []; window.chrome = window.chrome || {}; window.chrome.webview = { addEventListener: (_, f) => l.push(f), postMessage: m => { if (m.cmd === 'ready') for (const [part, value] of Object.entries(state)) for (const f of l) f({ data: { type: 'state', part, value } }); } }; }, state);
    await page.goto('https://brume.test/index.html'); await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(300);
    c.places = await page.evaluate(() => {
      const found = {}; const put = (name, e) => { if (!e) return; const b = e.getBoundingClientRect(); if (b.width) found[name] = [b.left, b.top, b.right, b.bottom].map(x => Math.round(x * 1000) / 1000); };
      const q = s => document.querySelector(s);
      for (const t of document.querySelectorAll('[data-tab]')) { const id = t.dataset.tab; put('tab ' + id, t); put('close-tab ' + id, t.querySelector('.tab-close')); put('mute-tab ' + id, t.querySelector('.tab-sound')); }
      put('new-tab', q('.new-tab')); put('collapse', q('.sidebar-top button'));
      const nav = document.querySelectorAll('.toolbar-group')[0].children; put('back', nav[0]); put('forward', nav[1]); put('reload', nav[2]);
      put('site', q('#site-button')); put('address', q('.address-field')); const chips = [...document.querySelectorAll('.chip')]; put('blocked', chips.pop()); put('zoom', chips.pop());
      put('bookmark', q('#bookmark-button')); put('veil', q('#veil-button')); put('mullvad', q('#mullvad-button')); put('downloads', q('#downloads-button')); put('menu', q('#menu-button'));
      const w = document.querySelectorAll('.window-control'); put('minimize', w[0]); put('maximize', w[1]); put('close', w[2]);
      // Hidden by the list that scrolls: only what can be seen counts.
      const list = q('.tabs').getBoundingClientRect(); for (const n in found) if (n.includes('tab ') && n !== 'new-tab') { const f = found[n]; f[0] = Math.max(f[0], list.left); f[2] = Math.min(f[2], list.right); f[1] = Math.max(f[1], list.top); f[3] = Math.min(f[3], list.bottom); if (f[2] <= f[0] || f[3] <= f[1]) delete found[n]; }
      return found; });
    const seen = await page.evaluate(() => [innerWidth, innerHeight, devicePixelRatio]); console.log(name, seen); out[name] = c; await browser.close();
  }
  // One place on each line.
  const text = JSON.stringify(out, null, 2).replace(/\[\s+([-\d.]+),\s+([-\d.]+),\s+([-\d.]+),\s+([-\d.]+)\s+\]/g, '[$1, $2, $3, $4]');
  fs.writeFileSync(root + '/native/tests/states/places.json', text + '\n');
})();
