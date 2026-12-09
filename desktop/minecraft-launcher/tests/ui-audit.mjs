// Click test for the launcher screens, run against the REAL app over the DevTools protocol.
//
//   1. Start Nodexity with NODEXITY_DATA_DIR on a throwaway folder (one instance already made), its own
//      WEBVIEW2_USER_DATA_FOLDER and WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333
//   2. node --experimental-websocket desktop/minecraft-launcher/tests/ui-audit.mjs [port]
//
// Every step is a real mouse click (Input.dispatchMouseEvent). After each click it checks that something
// on the page started animating or transitioning (so nothing is a dead click), and at the end it turns
// reduce-motion on and checks that nothing in the launcher moves. It also fails when the launcher's
// stylesheet is not applied (an unstyled build).
const port = process.argv[2] || '9333';
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const ws = new WebSocket(targets.find((t) => t.type === 'page').webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const pending = {};
ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && pending[d.id]) { pending[d.id](d); delete pending[d.id]; } };
const send = (method, params = {}) => new Promise((r) => { const i = ++id; pending[i] = r; ws.send(JSON.stringify({ id: i, method, params })); });
const run = async (expr) => {
  const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  if (r.result.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description || 'eval failed');
  return r.result.result.value;
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const results = [];
const check = (name, ok, detail = '') => { results.push({ name, ok }); console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? '  ' + detail : ''}`); };

// The centre of the first element matching `find` (a JS expression), scrolled into view.
const centre = (find) => run(`(() => { const e = ${find}; if (!e) return null; e.scrollIntoView({ block: 'center' }); const b = e.getBoundingClientRect(); return [Math.round(b.x + b.width / 2), Math.round(b.y + b.height / 2)]; })()`);
const byText = (text, scope = 'button', within = 'document') => `[...(${within}).querySelectorAll('${scope}')].find((x) => x.innerText.trim().startsWith(${JSON.stringify(text)}))`;

// Click it for real, then report what started to move in the next 700 ms.
async function click(name, find, { expectMotion = true } = {}) {
  const at = await centre(find);
  if (!at) { check(`${name}: found`, false); return false; }
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: at[0], y: at[1], button: 'none' });
  await run(`window.__t0 = performance.now(); window.__seen = 0; window.__obs = setInterval(() => { const n = (document.querySelector('main') || document).getAnimations({ subtree: true }).filter((a) => a.currentTime !== null && a.currentTime < 700 && !(a.effect && a.effect.getTiming().iterations === Infinity)).length; if (n > window.__seen) window.__seen = n; }, 30); 0`);
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: at[0], y: at[1], button: 'left', clickCount: 1 });
  await sleep(60);
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: at[0], y: at[1], button: 'left', clickCount: 1 });
  await sleep(750);
  const seen = await run('clearInterval(window.__obs); window.__seen');
  if (expectMotion) check(`${name}: animates`, seen > 0, `(${seen} animations started)`);
  return true;
}
const text = (sel = 'main') => run(`(document.querySelector('${sel}') || document.body).innerText`);

// The first-run tour covers the app; skip it like a person would.
if (await run(`!!${byText('Skip tour')}`)) await click('skip the tour', byText('Skip tour'), { expectMotion: false });
await sleep(600);

// --- The stylesheet must be applied -------------------------------------------------------------
await click('open Play', `[...document.querySelectorAll('button')].find((x) => x.innerText.trim() === 'Play' && x.getBoundingClientRect().x < 100)`, { expectMotion: false });
await sleep(800);
const styled = await run(`(() => { const probe = document.createElement('div'); probe.className = 'lc-loaders'; document.body.appendChild(probe); const d = getComputedStyle(probe).display; probe.remove(); const rules = [...document.styleSheets].some((s) => { try { return [...s.cssRules].some((r) => r.selectorText && r.selectorText.includes('.lc-card')); } catch (e) { return false; } }); return { grid: d, rules }; })()`);
check('launcher stylesheet is applied (.lc-loaders is a grid)', styled.grid === 'grid');
check('launcher rules are in a loaded stylesheet', styled.rules === true);

// --- Tabs ---------------------------------------------------------------------------------------
await click('Browse tab', byText('Browse', 'button', 'document.querySelector("main")'));
check('Browse shows search', /Search|Browse/.test(await text()));
await click('Account tab', byText('Account', 'button', 'document.querySelector("main")'));
await click('Library tab', byText('Library', 'button', 'document.querySelector("main")'));

// --- Create: every loader tile, art present and animated -----------------------------------------
await click('New instance', byText('New instance', 'button', 'document.querySelector("main")'));
for (const name of ['Vanilla', 'Fabric', 'Quilt', 'NeoForge', 'Forge']) {
  await click(`loader ${name}`, byText(name, 'button.lc-loader', 'document'));
  const state = await run(`(() => { const b = ${byText(name, 'button.lc-loader', 'document')}; const s = b.querySelector('svg'); const r = s && s.getBoundingClientRect(); return { checked: b.getAttribute('aria-checked'), svg: !!s, w: r ? Math.round(r.width) : 0, anim: s ? s.querySelector('.lc-art-body').getAnimations().length : 0 }; })()`);
  check(`loader ${name}: selected, art drawn, floating`, state.checked === 'true' && state.svg && state.w > 30 && state.anim > 0, JSON.stringify(state));
}
await click('Cancel', byText('Cancel', 'button', 'document.querySelector("main")'));

// --- Library card and instance tabs --------------------------------------------------------------
if (await click('open first instance', 'document.querySelector(".lc-card .lc-open")')) {
  for (const tab of ['Worlds', 'Log', 'Settings', 'Content']) await click(`instance tab ${tab}`, byText(tab, 'button', 'document.querySelector("main")'));
  await click('Settings tab (again)', byText('Settings', 'button', 'document.querySelector("main")'));
  await click('Content tab (back)', byText('Content', 'button', 'document.querySelector("main")'));
  await click('back to Library', byText('Library', 'button', 'document.querySelector("main")'));
}

// --- Browse: open a card (dialog) and close it ----------------------------------------------------
await click('Browse tab (2)', byText('Browse', 'button', 'document.querySelector("main")'));
await sleep(2500);
if (await click('open a result card', 'document.querySelector(".lc-hit")')) {
  check('dialog opens', (await run('!!document.querySelector("[role=dialog]")')) === true);
  await click('close dialog', 'document.querySelector("[role=dialog] button[aria-label], [role=dialog] .lc-x, [role=dialog] button")');
}

// --- Reduce motion: nothing in the launcher may move ----------------------------------------------
await run(`document.querySelector('.reduce-motion') || document.querySelector('.app, #app, body > div').classList.add('reduce-motion'); 0`);
await click('Library (reduced motion)', byText('Library', 'button', 'document.querySelector("main")'), { expectMotion: false });
await sleep(300);
const moving = await run(`document.querySelector('main').getAnimations({ subtree: true }).length`);
check('reduce-motion: nothing animates in the launcher', moving === 0, `(${moving} running)`);
await run(`document.querySelector('.reduce-motion')?.classList.remove('reduce-motion'); 0`);

const failed = results.filter((r) => !r.ok);
console.log(`\n${results.length - failed.length}/${results.length} passed`);
process.exit(failed.length ? 1 : 0);
