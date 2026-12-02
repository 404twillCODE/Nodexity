#!/usr/bin/env node
// Nodexity self-test: drives the real packaged app with Playwright on Windows,
// macOS and Linux. Throwaway data folder, made-up data, silent.
// See SELFTEST.md at the repo root.
import { _electron as electron } from 'playwright-core';
import { execFile, execFileSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import https from 'node:https';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { UI } from './selectors.mjs';
import { osScreenshot } from './capture.mjs';
import {
  makeThrowawayRoot,
  assertThrowawayRoot,
  assertAppUsesRoot,
  appEnv,
  realDataDir,
  realDataFingerprint,
} from './safety.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const APP_DIR = path.resolve(HERE, '..');
const IS_CI = !!process.env.CI;
const args = parseArgs(process.argv.slice(2));

const CFG = {
  paperVersion: process.env.SELFTEST_PAPER_VERSION || '1.21.11',
  serverName: 'selftest-alpha',
  port: Number(process.env.SELFTEST_PORT || 25591),
  plugins: ['LuckPerms', 'Chunky', 'ViaVersion', 'TAB', 'WorldEdit'],
  pluginTarget: 3,
  doneTimeoutMs: Number(process.env.SELFTEST_DONE_TIMEOUT_MS || 300000),
  outDir: path.resolve(args.out || process.env.SELFTEST_OUT || path.join(APP_DIR, 'selftest-output')),
  cacheDir: path.resolve(process.env.SELFTEST_CACHE || path.join(os.tmpdir(), 'nodexity-selftest-cache')),
  // Visible local runs on Windows open on the secondary monitor (see SELFTEST.md).
  placeWindow: process.env.SELFTEST_PLACE_WINDOW
    ? process.env.SELFTEST_PLACE_WINDOW !== '0'
    : !IS_CI && process.platform === 'win32',
  bounds: { x: 1600, y: -940, width: 1280, height: 800 },
  keep: process.env.SELFTEST_KEEP === '1',
};

const results = [];
const screens = [];
const pageErrors = [];
const appOutput = []; // last lines of the app's own stdout/stderr + exit info
const keepLine = (tag, chunk) => String(chunk).split(/\r?\n/).filter(Boolean).forEach((l) => { appOutput.push(`${tag} ${l.slice(0, 300)}`); if (appOutput.length > 80) appOutput.shift(); });
const meta = { platform: `${process.platform}-${process.arch}`, startedAt: new Date().toISOString() };
let electronApp = null;
let page = null;
let root = null;
let shotIndex = 0;
const realFingerprintBefore = realDataFingerprint();

// ---------------------------------------------------------------- utilities
function parseArgs(list) {
  const out = {};
  for (let i = 0; i < list.length; i += 1) {
    if (list[i].startsWith('--')) out[list[i].slice(2)] = list[i + 1] && !list[i + 1].startsWith('--') ? list[++i] : true;
  }
  return out;
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const log = (...m) => console.log(`[selftest ${new Date().toISOString().slice(11, 19)}]`, ...m);

class Skip extends Error {}
class NotInApp extends Error {}

async function step(name, fn, { critical = false } = {}) {
  const t0 = Date.now();
  log(`> ${name}`);
  try {
    const detail = await fn();
    results.push({ name, status: 'PASS', ms: Date.now() - t0, detail: detail || '' });
    return true;
  } catch (err) {
    const status = err instanceof Skip ? 'SKIP' : err instanceof NotInApp ? 'NOT-IN-APP' : 'FAIL';
    const detail = String(err && err.message ? err.message : err).split('\n')[0].slice(0, 400);
    results.push({ name, status, ms: Date.now() - t0, detail });
    log(`  ${status}: ${detail}`);
    if (status === 'FAIL') await screen(`fail-${name}`).catch(() => {});
    if (critical && status === 'FAIL') throw new Error(`critical step failed: ${name}`);
    return false;
  }
}

function findExecutable(given) {
  if (given) return path.resolve(given);
  const rel = path.join(APP_DIR, 'release');
  const candidates =
    process.platform === 'win32'
      ? [path.join(rel, 'win-unpacked', 'Nodexity.exe')]
      : process.platform === 'darwin'
        ? ['mac-arm64', 'mac', 'mac-universal'].map((d) => path.join(rel, d, 'Nodexity.app', 'Contents', 'MacOS', 'Nodexity'))
        : [path.join(rel, 'linux-unpacked', 'nodexity-desktop'), path.join(rel, 'linux-unpacked', 'nodexity')];
  const hit = candidates.find((c) => fs.existsSync(c));
  if (!hit) throw new Error(`Packaged app not found. Build it first (see SELFTEST.md). Looked in: ${candidates.join(', ')}`);
  return hit;
}

async function windowBounds() {
  if (!electronApp) return null;
  return electronApp
    .evaluate(({ BrowserWindow, screen: scr }) => {
      const w = BrowserWindow.getAllWindows()[0];
      if (!w) return null;
      const b = w.getBounds();
      const d = scr.getDisplayMatching(b);
      return { ...b, display: d.bounds, primary: d.id === scr.getPrimaryDisplay().id };
    })
    .catch(() => null);
}

async function pageText() {
  if (!page) return '';
  const t = await page.locator('body').innerText({ timeout: 5000 }).catch(() => '');
  return t.replace(/[ \t]+/g, ' ').replace(/\n{2,}/g, '\n').trim();
}

async function screen(name) {
  const safe = `${String(++shotIndex).padStart(2, '0')}-${name.replace(/[^a-z0-9]+/gi, '-').toLowerCase()}`.slice(0, 80);
  const file = path.join(CFG.outDir, 'screens', `${safe}.png`);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const bounds = await windowBounds();
  // On a real desktop a screen picture can show other windows, so it is off unless asked for.
  let how = 'page';
  if (IS_CI || process.env.SELFTEST_OS_SCREENSHOTS === '1') how = await osScreenshot(file, { bounds, page, wholeScreen: IS_CI });
  else await page.screenshot({ path: file, timeout: 10000 }).catch(() => { how = 'none'; });
  const text = (await pageText()).slice(0, 1500);
  screens.push({ name: safe, file: path.relative(CFG.outDir, file), how, text });
  return file;
}

const byText = (t, exact = true) => page.getByText(t, { exact });
const button = (t) => page.getByRole('button', { name: t, exact: true });

async function visible(locator, timeout = 1500) {
  try {
    await locator.first().waitFor({ state: 'visible', timeout });
    return true;
  } catch {
    return false;
  }
}

async function setToggle(label, value) {
  const input = page.locator(`input[aria-label="${label}"]`).first();
  await input.waitFor({ state: 'attached', timeout: 5000 });
  if ((await input.isChecked()) !== value) {
    await input.locator('xpath=..').click();
    await sleep(150);
  }
  if ((await input.isChecked()) !== value) throw new Error(`toggle "${label}" did not switch to ${value}`);
}

async function api(fnName, ...a) {
  return page.evaluate(([n, rest]) => window.electronAPI.server[n](...rest), [fnName, a]);
}

async function listArr(fn, key) {
  const r = await api(fn, CFG.serverName);
  return Array.isArray(r) ? r : (r && r[key]) || [];
}

async function findServer() {
  const list = (await api('listServers')) || [];
  return list.find((s) => s.name === CFG.serverName || s.id === CFG.serverName || s.displayName === CFG.serverName) || null;
}

async function waitFor(cond, timeout, label, every = 1000) {
  const end = Date.now() + timeout;
  let last;
  while (Date.now() < end) {
    last = await cond().catch((e) => {
      last = e;
      return false;
    });
    if (last) return last;
    await sleep(every);
  }
  throw new Error(`timed out after ${Math.round(timeout / 1000)}s waiting for ${label}`);
}

/** Test-only: wrap an IPC handler in the main process (delay and/or replace). */
async function overrideHandler(channel, { delayMs = 0, replaceWith } = {}) {
  return electronApp.evaluate(
    ({ ipcMain }, [ch, ms, rep, hasRep]) => {
      const map = ipcMain._invokeHandlers;
      if (!map || typeof map.get !== 'function' || !map.get(ch)) return false;
      globalThis.__selftestOrig = globalThis.__selftestOrig || {};
      if (!globalThis.__selftestOrig[ch]) globalThis.__selftestOrig[ch] = map.get(ch);
      const orig = globalThis.__selftestOrig[ch];
      map.set(ch, async (...a) => {
        if (ms) await new Promise((r) => setTimeout(r, ms));
        return hasRep ? rep : orig(...a);
      });
      return true;
    },
    [channel, delayMs, replaceWith === undefined ? null : replaceWith, replaceWith !== undefined]
  );
}
async function restoreHandler(channel) {
  return electronApp.evaluate(({ ipcMain }, ch) => {
    const orig = globalThis.__selftestOrig && globalThis.__selftestOrig[ch];
    if (orig) ipcMain._invokeHandlers.set(ch, orig);
    return !!orig;
  }, channel);
}

function download(url, dest) {
  return new Promise((resolve, reject) => {
    const req = https.get(url, { headers: { 'User-Agent': 'nodexity-selftest' } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        download(new URL(res.headers.location, url).toString(), dest).then(resolve, reject);
        return;
      }
      if (res.statusCode !== 200) {
        res.resume();
        reject(new Error(`HTTP ${res.statusCode} for ${url}`));
        return;
      }
      const tmp = `${dest}.part`;
      const out = fs.createWriteStream(tmp);
      res.pipe(out);
      out.on('finish', () => out.close(() => (fs.renameSync(tmp, dest), resolve(dest))));
      out.on('error', reject);
    });
    req.setTimeout(120000, () => req.destroy(new Error('download timed out')));
    req.on('error', reject);
  });
}

async function getJson(url) {
  const file = path.join(os.tmpdir(), `nodexity-selftest-json-${process.pid}-${Date.now()}.json`);
  await download(url, file);
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } finally {
    fs.rmSync(file, { force: true });
  }
}

/** Paper jar from papermc.io (Fill v3 API), cached between runs, sha256-checked. */
async function cachedPaperJar() {
  fs.mkdirSync(CFG.cacheDir, { recursive: true });
  const jar = path.join(CFG.cacheDir, `paper-${CFG.paperVersion}.jar`);
  if (fs.existsSync(jar)) return jar;
  const build = await getJson(`https://fill.papermc.io/v3/projects/paper/versions/${CFG.paperVersion}/builds/latest`);
  const dl = build.downloads && build.downloads['server:default'];
  if (!dl || !dl.url) throw new Error('papermc.io returned no download');
  const tmp = `${jar}.download`;
  await download(dl.url, tmp);
  const sum = crypto.createHash('sha256').update(fs.readFileSync(tmp)).digest('hex');
  if (dl.checksums && dl.checksums.sha256 && sum !== dl.checksums.sha256) {
    fs.rmSync(tmp, { force: true });
    throw new Error('Paper jar checksum mismatch');
  }
  fs.renameSync(tmp, jar);
  return jar;
}

const RUNTIME_DIRS = ['cache', 'libraries', 'versions'];
function copyDir(src, dst) {
  if (fs.existsSync(src)) fs.cpSync(src, dst, { recursive: true, force: false, errorOnExist: false });
}
/** Seeds Paper's own download cache (Mojang jar, libraries) to keep CI fast. */
function seedPaperRuntime(serverDir) {
  const from = path.join(CFG.cacheDir, `paper-runtime-${CFG.paperVersion}`);
  if (!fs.existsSync(from)) return 'no cache yet';
  for (const d of RUNTIME_DIRS) copyDir(path.join(from, d), path.join(serverDir, d));
  return 'seeded from cache';
}
function savePaperRuntime(serverDir) {
  const to = path.join(CFG.cacheDir, `paper-runtime-${CFG.paperVersion}`);
  if (fs.existsSync(to)) return;
  for (const d of RUNTIME_DIRS) copyDir(path.join(serverDir, d), path.join(to, d));
}

async function serverDir() {
  const settings = (await api('getAppSettings')) || {};
  const s = await findServer();
  if (s && s.path) return s.path;
  return path.join(settings.serversDirectory || '', s ? s.name || s.id : CFG.serverName);
}

// ------------------------------------------------------------- app control
async function launch(label) {
  const executablePath = findExecutable(args.app || process.env.SELFTEST_APP);
  const launchArgs = ['--mute-audio'];
  if (process.platform === 'linux') launchArgs.push('--no-sandbox');
  log(`launching ${executablePath} (${label})`);
  electronApp = await electron.launch({
    executablePath,
    args: launchArgs,
    env: appEnv(root),
    cwd: root,
    timeout: 90000,
  });
  if (CFG.placeWindow) {
    await electronApp.evaluate(({ BrowserWindow, app }, b) => {
      const place = (w) => {
        try {
          w.setBounds(b);
        } catch {
          /* ignore */
        }
      };
      BrowserWindow.getAllWindows().forEach(place);
      app.on('browser-window-created', (_e, w) => {
        place(w);
        w.once('ready-to-show', () => place(w));
      });
    }, CFG.bounds);
  }
  const proc = electronApp.process();
  proc.stdout?.on('data', (d) => keepLine('out>', d));
  proc.stderr?.on('data', (d) => keepLine('err>', d));
  proc.once('exit', (code, signal) => keepLine('exit>', `${label}: code=${code} signal=${signal} at ${new Date().toISOString().slice(11, 19)}`));
  page = await electronApp.firstWindow({ timeout: 90000 });
  page.on('crash', () => keepLine('page>', 'renderer crashed'));
  page.on('close', () => keepLine('page>', `window closed at ${new Date().toISOString().slice(11, 19)}`));
  page.on('pageerror', (e) => pageErrors.push(String(e.message || e).slice(0, 300)));
  page.on('console', (m) => {
    if (m.type() === 'error') pageErrors.push(`console: ${m.text().slice(0, 300)}`);
  });
  if (CFG.placeWindow) {
    await electronApp.evaluate(({ BrowserWindow }, b) => BrowserWindow.getAllWindows()[0]?.setBounds(b), CFG.bounds);
  }
  const userData = await electronApp.evaluate(({ app }) => app.getPath('userData'));
  assertAppUsesRoot(userData, root); // throws -> run aborts before any click
  meta.userData = userData;
  meta[`window_${label}`] = await windowBounds();
  await page.waitForLoadState('domcontentloaded');
}

async function closeApp(label) {
  if (!electronApp) return 'not running';
  const proc = electronApp.process();
  const exited = new Promise((r) => proc.once('exit', (code) => r(code)));
  // Same path as the title-bar close button: closes the window, app quits.
  await electronApp.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.close()).catch(() => {});
  const code = await Promise.race([exited, sleep(20000).then(() => 'timeout')]);
  electronApp = null;
  page = null;
  if (code === 'timeout') {
    try {
      proc.kill();
    } catch {
      /* ignore */
    }
    throw new Error(`${label}: app did not exit within 20s of closing its window`);
  }
  return `exit code ${code}`;
}

function killLeftovers() {
  // Only processes whose command line contains our unique throwaway path.
  if (!root) return;
  try {
    if (process.platform === 'win32') {
      const ps = `Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -and $_.CommandLine.Contains('${root.replace(/'/g, "''")}') } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`;
      execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', ps], { windowsHide: true, timeout: 30000 });
    } else {
      execFileSync('pkill', ['-f', root], { timeout: 10000 });
    }
  } catch {
    /* nothing left */
  }
}

// ------------------------------------------------------------------ the run
async function main() {
  fs.rmSync(CFG.outDir, { recursive: true, force: true });
  fs.mkdirSync(CFG.outDir, { recursive: true });
  root = makeThrowawayRoot();
  assertThrowawayRoot(root);
  meta.root = root;
  meta.config = { paperVersion: CFG.paperVersion, port: CFG.port, placeWindow: CFG.placeWindow };
  log(`throwaway folder: ${root}`);

  await step('Java is available for test servers', async () => {
    const out = await new Promise((resolve, reject) =>
      execFile('java', ['-version'], (err, so, se) => (err ? reject(new Error(`java not on PATH: ${err.message}`)) : resolve(`${se}${so}`)))
    );
    meta.java = out.split('\n')[0].trim();
    return meta.java;
  });

  await step('Launch app on a fresh throwaway data folder', async () => {
    await launch('first');
    return `userData=${meta.userData}`;
  }, { critical: true });

  await step('Window placement (local visible runs)', async () => {
    const b = await windowBounds();
    meta.windowMeasured = b;
    if (!CFG.placeWindow) throw new Skip('window placement only applies to local Windows runs');
    if (Math.abs(b.x - CFG.bounds.x) > 20 || Math.abs(b.y - CFG.bounds.y) > 20) {
      throw new Error(`window landed at ${b.x},${b.y} ${b.width}x${b.height}, wanted ${CFG.bounds.x},${CFG.bounds.y}`);
    }
    if (b.primary) throw new Error('window is on the primary display');
    return `at ${b.x},${b.y} ${b.width}x${b.height} on display ${JSON.stringify(b.display)}`;
  });

  // First run -----------------------------------------------------------
  await step('First run: boot sequence shows', async () => {
    await page.getByText(UI.boot.title).first().waitFor({ timeout: 20000 });
    await screen('first-run-boot');
    await page.keyboard.press('Space'); // "Press any key or click to skip"
  });

  const reachedDetection = await step('First run: system detection screen', async () => {
    await byText(UI.detection.heading).waitFor({ timeout: 20000 });
    const cont = button(UI.detection.continue);
    await waitFor(async () => cont.isEnabled(), 30000, 'CONTINUE to enable (Java detected)', 500).catch(async (e) => {
      const t = await pageText();
      if (t.includes(UI.detection.actionNeeded)) throw new Error('setup says Java is missing (Action needed)');
      throw e;
    });
    await screen('first-run-detection');
    await cont.click();
  }, { critical: true });

  await step('First run: setup options (preset off, quiet notifications)', async () => {
    if (!reachedDetection) throw new Skip('detection failed');
    await byText(UI.setupOptions.heading).waitFor({ timeout: 15000 });
    await screen('setup-options-storage');
    const t = UI.setupOptions.toggles;
    // Toggle inputs are visually hidden checkboxes, so test presence, not visibility.
    const has = async (label) => (await page.locator(`input[aria-label="${label}"]`).count()) > 0;
    let presetSeen = false;
    for (let i = 0; i < 6; i += 1) {
      await sleep(300);
      if (await has(t.preset)) {
        presetSeen = true;
        await setToggle(t.preset, false);
      }
      if (await has(t.bootSequence)) {
        await setToggle(t.tray, false);
        await setToggle(t.startWithOs, false);
      }
      if (await has(t.notifyStatus)) {
        await setToggle(t.notifyStatus, false);
        await setToggle(t.notifyCrashes, false);
        await setToggle(t.notifyUpdates, false);
      }
      if (await visible(button(UI.setupOptions.finish), 300)) break;
      await button(UI.setupOptions.next).click();
      await sleep(250);
    }
    if (!presetSeen) throw new Error('never saw the "Create my first server" toggle');
    await screen('setup-options-last');
    await button(UI.setupOptions.finish).click();
    await waitFor(async () => (await api('isSetupComplete')) === true, 30000, 'setup to complete');
    const s = await api('getAppSettings');
    if (s.startWithWindows) throw new Error('start-with-OS got switched on');
    return `serversDirectory=${s.serversDirectory}`;
  });

  await step('Empty state: server list with no servers', async () => {
    await byText(UI.serverList.emptyHeading).waitFor({ timeout: 30000 });
    await button(UI.serverList.createButton).first().waitFor({ timeout: 5000 });
    const list = await api('listServers');
    if (list.length) throw new Error(`expected no servers, found ${list.length}`);
    await screen('empty-server-list');
  });

  await step('Settings: turn off automatic update checks', async () => {
    await button('SETTINGS').first().click();
    await page.getByRole('heading', { name: UI.settings.heading, exact: true }).waitFor({ timeout: 10000 });
    await setToggle(UI.settings.autoUpdateToggle, false);
    if (await visible(button('SAVE'), 500)) await button('SAVE').click();
    await waitFor(async () => (await api('getAppSettings')).autoUpdateCheck === false, 10000, 'autoUpdateCheck=false saved');
    await button('SERVERS').first().click();
  });

  // Error and slow states in the create dialog ------------------------
  // The dialog is a layer over the dashboard, which has buttons with the same names.
  const modal = () => page.locator('.app-modal-layer');
  const openCreate = async () => {
    await button(UI.serverList.createButton).first().click();
    await modal().getByRole('heading', { name: UI.create.heading, exact: true }).waitFor({ timeout: 10000 });
    for (const flow of UI.create.flows) await modal().getByRole('button', { name: flow, exact: true }).waitFor({ timeout: 3000 });
    await modal().getByRole('button', { name: UI.create.customFlow, exact: true }).click();
  };
  const pickType = async (name) => {
    await modal().getByText(new RegExp(`^\\s*${esc(name)}\\b`)).first().click();
    await sleep(300);
    if (!(await visible(byText(UI.create.versionLabel), 800)) && !(await visible(button(UI.create.browse), 200))) {
      await button(UI.create.next).click();
    }
  };
  // The dialog's main button sits right before its CANCEL button.
  const modalPrimary = () => button(UI.create.cancel).last().locator('xpath=preceding-sibling::button[1]');
  const cancelCreate = async () => {
    if (await visible(button(UI.create.cancel), 500)) await button(UI.create.cancel).last().click();
    await sleep(300);
  };

  await step('Error state: version list fails to load', async () => {
    const ok = await overrideHandler('get-vanilla-versions', { replaceWith: [] });
    if (!ok) throw new Skip('could not hook IPC handler in this Electron version');
    try {
      await openCreate();
      await pickType(UI.create.typeVanilla);
      await page.getByText(UI.create.versionsFailed).first().waitFor({ timeout: 10000 });
      await screen('error-versions-failed');
    } finally {
      await restoreHandler('get-vanilla-versions');
      await cancelCreate();
    }
  });

  // Create a Paper server --------------------------------------------
  let created = false;
  await step(`Create Paper ${CFG.paperVersion} server through the app`, async () => {
    const hooked = await overrideHandler('get-paper-versions', { delayMs: 4000 });
    try {
      await openCreate();
      await pickType(UI.create.typePaper);
      if (hooked) {
        // Slow state: the loading text must show while versions are on their way.
        await page.getByText(UI.create.loadingVersions).first().waitFor({ timeout: 3000 });
        await screen('slow-loading-versions');
        meta.slowState = 'Loading versions... shown during a 4s delay';
      }
      await waitFor(
        async () =>
          (await visible(page.getByText(UI.create.versionsFailed), 200)) ||
          (await visible(page.getByRole('button', { name: new RegExp(`^${esc(CFG.paperVersion)}\\b`) }), 200)),
        60000,
        'Paper version list'
      );
      if (await visible(page.getByText(UI.create.versionsFailed), 200)) {
        await screen('paper-versions-failed');
        throw new Error('Paper version list failed to load ("Failed to load versions")');
      }
      await page.getByRole('button', { name: new RegExp(`^${esc(CFG.paperVersion)}\\b`) }).first().click();
      await button(UI.create.next).click();
      await fillCreateSettings();
      await modalPrimary().click();
      await waitFor(findServer, 240000, 'server to appear after create (jar download)', 2000);
      created = true;
    } finally {
      if (hooked) await restoreHandler('get-paper-versions');
      if (!created) await cancelCreate();
    }
  });

  async function fillCreateSettings() {
    await page.getByPlaceholder(UI.create.namePlaceholder).fill(CFG.serverName);
    const port = page.locator('input[type="number"]').last();
    await port.fill(String(CFG.port));
    if ((await page.locator(`input[aria-label="${UI.create.autoStartToggle}"]`).count()) > 0) {
      await setToggle(UI.create.autoStartToggle, false);
    }
    await screen('create-server-settings');
  }

  if (!created) {
    await step('Fallback: create server from a Paper jar (Manual type) so later steps can run', async () => {
      const jar = await cachedPaperJar();
      await electronApp.evaluate(({ dialog }, p) => {
        const fake = async () => ({ canceled: false, filePaths: [p] });
        try {
          dialog.showOpenDialog = fake;
        } catch {
          Object.defineProperty(dialog, 'showOpenDialog', { value: fake, configurable: true });
        }
      }, jar);
      let s;
      try {
        await openCreate();
        await pickType(UI.create.typeManual);
        await button(UI.create.browse).click();
        await page.getByText(path.basename(jar)).first().waitFor({ timeout: 10000 });
        await button(UI.create.next).click();
        await fillCreateSettings();
        await modalPrimary().click();
        s = await waitFor(findServer, 120000, 'server to appear after manual create', 2000);
        // The server list shows the folder as soon as the jar is copied, but the app writes
        // eula.txt and server.properties a moment later. Quitting the app before that leaves a
        // server without eula.txt and Paper stops at once (seen on Linux). Wait for the app.
        const sd = await serverDir();
        await waitFor(async () => fs.existsSync(path.join(sd, 'eula.txt')) && fs.existsSync(path.join(sd, 'server.properties')), 60000, 'app to finish creating the server (eula.txt)', 500);
      } catch (e) {
        await cancelCreate();
        throw e;
      }
      // Manual servers are stored with version "manual", which hides the plugin
      // browser. Record the real version so the plugin steps can be exercised.
      // The running app re-saves its config and would undo an edit, so quit it
      // first, edit the file, then start it again.
      const cfgFile = path.join(path.dirname(meta.userData), 'servers.json');
      await closeApp('before config patch');
      const cfg = JSON.parse(fs.readFileSync(cfgFile, 'utf8'));
      const key = Object.keys(cfg).find((k) => !k.startsWith('_') && (k === s.name || k === s.id || cfg[k].name === s.name));
      if (!key) throw new Error('could not find the new server in servers.json');
      cfg[key].version = CFG.paperVersion;
      cfg[key].serverType = 'paper';
      fs.writeFileSync(cfgFile, JSON.stringify(cfg, null, 2));
      await launch('after config patch');
      await waitFor(async () => (await visible(byText(UI.boot.title), 300)) || (await visible(button(UI.serverList.createButton), 300)) || (await visible(page.getByText(CFG.serverName, { exact: true }), 300)), 30000, 'app ready');
      if (await visible(byText(UI.boot.title), 300)) await page.keyboard.press('Space');
      await page.getByText(CFG.serverName, { exact: true }).first().waitFor({ timeout: 20000 });
      created = true;
      return `harness workaround: manual jar, config patched to type paper / ${CFG.paperVersion}`;
    });
  }

  // Start, console, stop ---------------------------------------------
  const openDetail = async () => {
    if (await visible(button(UI.detail.back), 300)) return;
    await button('SERVERS').first().click().catch(() => {});
    await page.getByText(CFG.serverName, { exact: true }).first().click();
    await button(UI.detail.back).waitFor({ timeout: 10000 });
  };
  const tab = async (name) => {
    await button(name).first().click();
    await sleep(400);
  };
  const consoleHas = async (needle) => (await pageText()).includes(needle);

  const portOpen = () =>
    new Promise((resolve) => {
      const s = net.connect({ port: CFG.port, host: '127.0.0.1', timeout: 3000 });
      const end = (v) => (s.destroy(), resolve(v));
      s.once('connect', () => end(true));
      s.once('error', () => end(false));
      s.once('timeout', () => end(false));
    });

  let running = false;
  const startServer = async (label) => {
    const dir = await serverDir();
    const seeded = seedPaperRuntime(dir);
    await openDetail();
    await button(UI.detail.start).click();
    await tab(UI.detail.tabs.console);
    await waitFor(async () => consoleHas('Done ('), CFG.doneTimeoutMs, `"Done (" in the console (${label})`, 2000);
    // Old console lines may still show an earlier "Done", so the app's own status and the port count too.
    await waitFor(async () => (await findServer())?.status === 'RUNNING', 60000, `app status RUNNING (${label})`);
    if (!(await portOpen())) throw new Error(`app says RUNNING but nothing listens on port ${CFG.port}`);
    running = true;
    savePaperRuntime(dir);
    return seeded;
  };

  await step('Start server and reach "Done"', async () => {
    if (!created) throw new Skip('no server');
    const seeded = await startServer('first start');
    try {
      await byText(UI.detail.statusRunning).first().waitFor({ timeout: 15000 });
    } catch (e) {
      const st = await findServer().catch(() => null);
      const tail = (await pageText()).split('\n').slice(-6).join(' | ').slice(0, 300);
      throw new Error(`console reached "Done" but the app does not show RUNNING (app status=${st && st.status}). Console tail: ${tail}`);
    }
    await screen('server-running-console');
    return `runtime cache: ${seeded}`;
  });

  await step('Console command', async () => {
    if (!running) throw new Skip('server not running');
    const input = page.locator(`[placeholder^="${UI.console.inputPlaceholderStart}"]`).first();
    await input.fill('say selftest-hello');
    await input.press('Enter');
    await waitFor(async () => consoleHas('[Server] selftest-hello'), 20000, "the server's reply to the say command");
    await input.fill('list');
    await input.press('Enter');
    await waitFor(async () => /There are 0 of a max/i.test(await pageText()), 20000, 'reply to "list"');
    await screen('console-command');
  });

  await step('Close with a running server asks first (cancel keeps app open)', async () => {
    if (!running) throw new Skip('server not running');
    // Without a running server the app closes for real and every later step would fail.
    const before = (await findServer())?.status;
    if (before !== 'RUNNING') throw new Error(`server is up but the app status is ${before}; not pressing close`);
    await electronApp.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.close());
    await page.getByText('Close Nodexity').first().waitFor({ timeout: 10000 });
    await screen('close-prompt');
    await button('CANCEL').last().click();
    await sleep(500);
    if (!(await findServer())) throw new Error('app state lost after cancel');
  });

  const stopServer = async () => {
    await openDetail();
    await button(UI.detail.stop).first().click();
    await waitFor(async () => (await findServer())?.status === 'STOPPED', 90000, 'status STOPPED');
    await byText(UI.detail.statusStopped).first().waitFor({ timeout: 15000 });
    await waitFor(async () => !(await portOpen()), 15000, `port ${CFG.port} to be free after stop`);
    running = false;
  };

  await step('Clean stop', async () => {
    if (!running) throw new Skip('server not running');
    await stopServer();
    const t = await pageText();
    await screen('server-stopped');
    if (!/Stopping (the )?server|Saving chunks|Closing Server/i.test(t)) return 'stopped (no shutdown lines visible in console)';
    return 'stopped with shutdown lines in console';
  });

  // Plugins ------------------------------------------------------------
  const installed = [];
  await step('Plugins: empty state', async () => {
    if (!created) throw new Skip('no server');
    await openDetail();
    if (!(await visible(button(UI.detail.tabs.plugins), 2000))) {
      const tabs = await page.locator('button').allInnerTexts();
      const chk = await api('checkJarSupportsPlugins', CFG.serverName);
      const cfg = await api('getServerConfig', CFG.serverName);
      throw new Error(`PLUGINS tab missing for a Paper server. api check=${JSON.stringify(chk)} type=${cfg && cfg.serverType} buttons=${tabs.map((t) => t.trim()).filter(Boolean).slice(0, 14).join('|')}`);
    }
    await tab(UI.detail.tabs.plugins);
    await byText(UI.plugins.heading).first().waitFor({ timeout: 10000 });
    await page.getByText(UI.plugins.empty).first().waitFor({ timeout: 10000 });
    await screen('plugins-empty');
  });

  await step('Plugins: search with no results (error/empty state)', async () => {
    if (!created) throw new Skip('no server');
    await page.getByRole('button', { name: UI.plugins.installOpen }).first().click();
    await page.getByText(UI.plugins.modalHeading).first().waitFor({ timeout: 10000 });
    const search = page.getByPlaceholder(UI.plugins.searchPlaceholder);
    await waitFor(async () => (await page.getByRole('button', { name: UI.plugins.install, exact: true }).count()) > 0, 60000, 'plugin list from Modrinth');
    await search.fill('zzzz-no-such-plugin-selftest');
    await page.getByText(UI.plugins.noResults).first().waitFor({ timeout: 15000 });
    await screen('plugins-no-results');
  });

  await step(`Plugins: install ${CFG.pluginTarget} through the app's plugin download`, async () => {
    if (!created) throw new Skip('no server');
    const search = page.getByPlaceholder(UI.plugins.searchPlaceholder);
    if (!(await visible(search, 1000))) throw new Skip('plugin browser not open');
    for (const name of CFG.plugins) {
      if (installed.length >= CFG.pluginTarget) break;
      await search.fill(name);
      await sleep(1200);
      const card = page
        .locator('div')
        // The exact title: a prefix would match add-ons too (Chunky / ChunkyBorder).
        .filter({ has: page.getByRole('heading', { name, exact: true }) })
        .filter({ has: page.getByRole('button', { name: UI.plugins.install, exact: true }) })
        .last();
      if (!(await visible(card, 3000))) continue;
      const before = (await listArr('listPlugins', 'plugins')).length;
      await card.getByRole('button', { name: UI.plugins.install, exact: true }).first().click();
      try {
        await waitFor(async () => (await listArr('listPlugins', 'plugins')).length > before, 90000, `${name} jar in plugins/`);
        installed.push(name);
      } catch {
        log(`  could not install ${name}`);
      }
    }
    await screen('plugins-installed-modal');
    if (await visible(button(UI.plugins.close), 500)) await button(UI.plugins.close).last().click();
    if (installed.length < CFG.pluginTarget) throw new Error(`only installed ${installed.length}: ${installed.join(', ') || 'none'}`);
    return installed.join(', ');
  });

  await step('Plugins: load on next start', async () => {
    if (!installed.length) throw new Skip('no plugins installed');
    await startServer('restart with plugins');
    const input = page.locator(`[placeholder^="${UI.console.inputPlaceholderStart}"]`).first();
    await input.fill('plugins');
    await input.press('Enter');
    await waitFor(async () => /Server Plugins|Bukkit Plugins|Paper Plugins/i.test(await pageText()), 20000, 'reply to "plugins"');
    // The list also names plugins that failed to load, so go by the server's own log.
    const logText = fs.readFileSync(path.join(await serverDir(), 'logs', 'latest.log'), 'utf8');
    const missing = installed.filter((n) => !logText.includes(`Enabling ${n} v`));
    await screen('plugins-loaded');
    await stopServer();
    if (missing.length) throw new Error(`not enabled by the server: ${missing.join(', ')}`);
    return `enabled: ${installed.join(', ')}`;
  });

  // Worlds ------------------------------------------------------------
  await step('Worlds: list', async () => {
    if (!created) throw new Skip('no server');
    await openDetail();
    await tab(UI.detail.tabs.worlds);
    await byText(UI.worlds.heading).first().waitFor({ timeout: 10000 });
    const worlds = await listArr('listWorlds', 'worlds');
    await screen('worlds-list');
    if (!worlds.length) throw new Error('no worlds listed after the server ran');
    return worlds.map((w) => w.name || w).join(', ');
  });
  await step('Worlds: create', async () => {
    throw new NotInApp('the app has no "create world" action');
  });
  await step('Worlds: rename', async () => {
    throw new NotInApp('the app has no "rename world" action');
  });
  await step('Worlds: back up', async () => {
    throw new NotInApp('no manual backup; only a timed auto-backup with no button to trigger or restore it');
  });
  await step('Worlds: delete (world_the_end)', async () => {
    if (!created) throw new Skip('no server');
    if (running) throw new Skip('server still running');
    const target = 'world_the_end';
    const worlds = (await listArr('listWorlds', 'worlds')).map((w) => w.name || w);
    if (!worlds.includes(target)) throw new Skip(`${target} not present (${worlds.join(', ')})`);
    const card = page
      .locator('div')
      .filter({ hasText: target })
      .filter({ has: page.getByRole('button', { name: UI.worlds.delete, exact: true }) })
      .last();
    await card.getByRole('button', { name: UI.worlds.delete, exact: true }).click();
    await page.getByRole('button', { name: UI.worlds.confirmDelete, exact: true }).first().click();
    await waitFor(async () => !(await listArr('listWorlds', 'worlds')).map((w) => w.name || w).includes(target), 30000, 'world removed');
    const dir = await serverDir();
    if (fs.existsSync(path.join(dir, target))) throw new Error('folder still on disk');
    await screen('world-deleted');
  });

  // Main screens --------------------------------------------------------
  await step('Server detail tabs render', async () => {
    if (!created) throw new Skip('no server');
    await openDetail();
    const seen = [];
    for (const t of [UI.detail.tabs.overview, UI.detail.tabs.console, UI.detail.tabs.files, UI.detail.tabs.properties, UI.detail.tabs.advanced]) {
      if (!(await visible(button(t), 2000))) throw new Error(`server tab ${t} missing`);
      await tab(t);
      await screen(`detail-${t.toLowerCase()}`);
      seen.push(t);
    }
    if ((await pageText()).length < 20) throw new Error('blank screen');
    return seen.join(', ');
  });

  await step('Main screens and settings tabs render', async () => {
    if (await visible(button(UI.detail.back), 300)) await button(UI.detail.back).click();
    for (const s of UI.sidebar) {
      await button(s).first().click();
      await sleep(500);
      await screen(`screen-${s.toLowerCase()}`);
      if (s === 'SETTINGS') {
        for (const t of UI.settings.tabs) {
          if (!(await visible(button(t), 500))) throw new Error(`settings tab ${t} missing`);
          await button(t).first().click();
          await sleep(300);
          await screen(`settings-${t.toLowerCase()}`);
        }
      }
    }
    await button('SERVERS').first().click();
  });

  await step('Clean quit', async () => closeApp('first session'), { critical: false });

  await step('Second launch keeps setup and server', async () => {
    await launch('second');
    await waitFor(async () => (await visible(button(UI.serverList.createButton), 300)) || (await visible(byText(UI.boot.title), 300)), 30000, 'app ready');
    if (await visible(byText(UI.boot.title), 300)) await page.keyboard.press('Space');
    if (await visible(byText(UI.detection.heading), 2000)) throw new Error('first-run setup shown again');
    if (created) await page.getByText(CFG.serverName, { exact: true }).first().waitFor({ timeout: 15000 });
    await screen('second-launch');
    return closeApp('second session');
  });
}

// --------------------------------------------------------------- reporting
function writeReport(fatal) {
  const fingerprintAfter = realDataFingerprint();
  meta.finishedAt = new Date().toISOString();
  meta.realDataUntouched = fingerprintAfter === realFingerprintBefore;
  meta.realDataDir = realDataDir();
  const failed = results.filter((r) => r.status === 'FAIL');
  if (!meta.realDataUntouched) failed.push({ name: 'Real data untouched', status: 'FAIL', detail: 'servers.json in the real data folder changed during the run' });
  if (fatal) failed.push({ name: 'Run', status: 'FAIL', detail: fatal });
  const report = { ok: failed.length === 0, meta, results, pageErrors: pageErrors.slice(0, 50), appOutput, screens };
  fs.writeFileSync(path.join(CFG.outDir, 'report.json'), JSON.stringify(report, null, 2));

  const lines = [];
  lines.push(`NODEXITY SELF-TEST ${report.ok ? 'PASSED' : 'FAILED'} on ${meta.platform}`);
  lines.push(`Java: ${meta.java || '?'} | Paper: ${CFG.paperVersion} | real data untouched: ${meta.realDataUntouched}`);
  if (meta.windowMeasured) lines.push(`Window: ${JSON.stringify(meta.windowMeasured)}`);
  lines.push('');
  for (const r of results) lines.push(`${r.status.padEnd(10)} ${r.name} (${(r.ms / 1000).toFixed(1)}s)${r.detail ? ` - ${r.detail}` : ''}`);
  if (fatal) lines.push(`FAIL       Run aborted - ${fatal}`);
  if (pageErrors.length) {
    lines.push('', `Page errors (${pageErrors.length}, first 10):`);
    pageErrors.slice(0, 10).forEach((e) => lines.push(`  ${e}`));
  }
  if (appOutput.length) {
    lines.push('', `App output / exit events (last ${Math.min(appOutput.length, 40)}):`);
    appOutput.slice(-40).forEach((l) => lines.push(`  ${l}`));
  }
  lines.push('', 'Key screens (text):');
  for (const s of screens) {
    lines.push(`--- ${s.name} [${s.how}]`);
    lines.push(s.text.split('\n').slice(0, 25).map((l) => `  ${l}`).join('\n'));
  }
  const text = lines.join('\n');
  fs.writeFileSync(path.join(CFG.outDir, 'report.txt'), text);
  console.log(`\n${text}\n`);
  if (process.env.GITHUB_ACTIONS) {
    const tail = appOutput.slice(-8).join(' || ').replace(/%/g, '%25').replace(/\r?\n/g, ' ');
    if (failed.length && tail) console.log(`::error title=App output ${meta.platform}::${tail}`);
    const gone = appOutput.filter((l) => l.startsWith('exit>') || l.startsWith('page>'));
    if (failed.length && gone.length) console.log(`::error title=App exit events ${meta.platform}::${gone.join(' || ')}`);
    for (const f of failed) console.log(`::error title=Self-test ${meta.platform}::${f.name}: ${String(f.detail).replace(/\r?\n/g, ' ')}`);
    if (process.env.GITHUB_STEP_SUMMARY) {
      const md = [`### Self-test ${meta.platform}: ${report.ok ? 'passed' : 'FAILED'}`, '', '| Result | Step | Detail |', '|---|---|---|'];
      for (const r of results) md.push(`| ${r.status} | ${r.name} | ${String(r.detail).replace(/\|/g, '/')} |`);
      fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${md.join('\n')}\n\n`);
    }
  }
  return report.ok;
}

let fatal = null;
try {
  await main();
} catch (err) {
  fatal = String(err && err.message ? err.message : err);
  log(`aborted: ${fatal}`);
} finally {
  if (electronApp) {
    try {
      await screen('final');
    } catch {
      /* ignore */
    }
    try {
      await closeApp('teardown');
    } catch {
      /* ignore */
    }
  }
  killLeftovers();
}
const ok = writeReport(fatal);
if (root && !CFG.keep) {
  await sleep(1000);
  try {
    fs.rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 1000 });
  } catch (e) {
    log(`could not remove ${root}: ${e.message}`);
  }
}
process.exit(ok ? 0 : 1);
