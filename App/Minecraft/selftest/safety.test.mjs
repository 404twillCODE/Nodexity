import { describe, it, expect, afterAll } from 'vitest';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {
  ROOT_PREFIX,
  assertThrowawayRoot,
  assertAppUsesRoot,
  makeThrowawayRoot,
  appEnv,
  realDataDir,
} from './safety.mjs';

const made = [];
afterAll(() => {
  for (const dir of made) fs.rmSync(dir, { recursive: true, force: true });
});

describe('self-test safety rails', () => {
  const env = {};

  it('refuses the real Nodexity data folder', () => {
    expect(() => assertThrowawayRoot(realDataDir(), { env })).toThrow();
  });

  it('refuses the user home folder and drive roots', () => {
    expect(() => assertThrowawayRoot(os.homedir(), { env })).toThrow();
    expect(() => assertThrowawayRoot(path.parse(process.cwd()).root, { env })).toThrow();
  });

  it('refuses a correctly named folder outside temp', () => {
    expect(() => assertThrowawayRoot(path.join(os.homedir(), `${ROOT_PREFIX}abc`), { env })).toThrow();
  });

  it('refuses a temp folder without the self-test prefix', () => {
    expect(() => assertThrowawayRoot(path.join(os.tmpdir(), 'nodexity'), { env })).toThrow();
  });

  it('refuses a nested path that tries to climb out of temp', () => {
    const sneaky = path.join(os.tmpdir(), `${ROOT_PREFIX}x`, '..', '..', `${ROOT_PREFIX}y`);
    expect(() => assertThrowawayRoot(sneaky, { env })).toThrow();
  });

  it('refuses a root that would contain the real data folder', () => {
    const fakeReal = path.join(os.tmpdir(), `${ROOT_PREFIX}outer`, 'AppData', '.nodexity');
    expect(() =>
      assertThrowawayRoot(path.join(os.tmpdir(), `${ROOT_PREFIX}outer`), { env, realDir: fakeReal })
    ).toThrow();
  });

  it('accepts a fresh throwaway root and redirects home + data into it', () => {
    const root = makeThrowawayRoot({});
    made.push(root);
    expect(path.basename(root).startsWith(ROOT_PREFIX)).toBe(true);
    const e = appEnv(root, { HOME: '/real', USERPROFILE: 'C:\\real', NODE_ENV: 'development' });
    expect(e.HOME.startsWith(root)).toBe(true);
    expect(e.USERPROFILE.startsWith(root)).toBe(true);
    expect(e.NODEXITY_DATA_DIR.startsWith(root)).toBe(true);
    expect(e.NODE_ENV).toBeUndefined();
  });

  it('aborts when the app reports a data path outside the root', () => {
    const root = makeThrowawayRoot({});
    made.push(root);
    expect(() => assertAppUsesRoot(realDataDir(), root)).toThrow();
    expect(assertAppUsesRoot(path.join(root, 'home', '.nodexity', '_app'), root)).toBe(true);
  });
});
