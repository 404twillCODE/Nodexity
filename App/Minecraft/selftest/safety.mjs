// Safety rails for the self-test. The self-test may only ever run against a
// freshly created throwaway folder inside the system temp folder (or the CI
// runner's temp folder). It must never see a real user's Nodexity data.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

export const ROOT_PREFIX = 'nodexity-selftest-run-';

/** Folders a throwaway root is allowed to live in. */
export function allowedParents(env = process.env) {
  const parents = [os.tmpdir()];
  if (env.RUNNER_TEMP) parents.push(env.RUNNER_TEMP);
  return parents.map((p) => path.resolve(p));
}

/** The real Nodexity data folder for the current (real) user. */
export function realDataDir(platform = process.platform, home = os.userInfo().homedir) {
  if (platform === 'win32') return path.join(home, 'AppData', 'Roaming', '.nodexity');
  if (platform === 'darwin') return path.join(home, 'Library', 'Application Support', '.nodexity');
  return path.join(home, '.nodexity');
}

function isInside(child, parent) {
  const rel = path.relative(parent, child);
  return !!rel && !rel.startsWith('..') && !path.isAbsolute(rel);
}

/**
 * Throws unless `root` is a throwaway self-test folder: directly inside an
 * allowed temp parent, named with ROOT_PREFIX, and not overlapping the real
 * data folder.
 */
export function assertThrowawayRoot(root, { env = process.env, realDir = realDataDir() } = {}) {
  if (!root || typeof root !== 'string') throw new Error('Self-test root is missing');
  const resolved = path.resolve(root);
  const base = path.basename(resolved);
  if (!base.startsWith(ROOT_PREFIX)) {
    throw new Error(`Self-test root must be named ${ROOT_PREFIX}*: ${resolved}`);
  }
  const parent = path.dirname(resolved);
  if (!allowedParents(env).some((p) => path.relative(p, parent) === '')) {
    throw new Error(`Self-test root must sit directly in the temp folder: ${resolved}`);
  }
  const real = path.resolve(realDir);
  if (resolved === real || isInside(resolved, real) || isInside(real, resolved)) {
    throw new Error(`Self-test root overlaps the real Nodexity data folder: ${resolved}`);
  }
  return resolved;
}

/** Creates a new, empty throwaway root and returns its path. */
export function makeThrowawayRoot(env = process.env) {
  const parent = env.RUNNER_TEMP || os.tmpdir();
  const root = fs.mkdtempSync(path.join(parent, ROOT_PREFIX));
  return assertThrowawayRoot(root, { env });
}

/** Throws unless the app's live data path is inside the throwaway root. */
export function assertAppUsesRoot(appPath, root) {
  const resolved = path.resolve(appPath || '');
  if (!isInside(resolved, path.resolve(root))) {
    throw new Error(`App is using ${resolved}, which is outside the throwaway folder ${root}. Aborting.`);
  }
  return true;
}

/** Environment for the app process: real env with home and data redirected. */
export function appEnv(root, base = process.env) {
  const home = path.join(root, 'home');
  fs.mkdirSync(home, { recursive: true });
  const env = { ...base };
  env.HOME = home;
  env.USERPROFILE = home;
  env.NODEXITY_DATA_DIR = path.join(root, 'data');
  delete env.HEXNODE_DATA_DIR;
  delete env.NODE_ENV;
  delete env.ELECTRON_RUN_AS_NODE;
  return env;
}

/** Fingerprint of the real data folder's config so we can prove we left it alone. */
export function realDataFingerprint(realDir = realDataDir()) {
  try {
    const st = fs.statSync(path.join(realDir, 'servers.json'));
    return `${st.size}:${st.mtimeMs}`;
  } catch {
    return 'absent';
  }
}
