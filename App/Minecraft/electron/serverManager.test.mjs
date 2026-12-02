import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { createRequire } from 'node:module';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import net from 'node:net';

const require = createRequire(import.meta.url);
const originalDataDir = process.env.NODEXITY_DATA_DIR;
const tempDir = await fs.mkdtemp(path.join(os.tmpdir(), 'nodexity-test-'));
process.env.NODEXITY_DATA_DIR = tempDir;
const config = require('./modules/config');
const lifecycle = require('./modules/server-lifecycle');
const files = require('./modules/file-ops');
const { formatBackupTimestamp } = require('./modules/system-info');

beforeAll(async () => {
  expect(config.NODEXITY_DIR).toBe(tempDir);
  await config.ensureDirectories();
});

afterAll(async () => {
  if (originalDataDir === undefined) delete process.env.NODEXITY_DATA_DIR;
  else process.env.NODEXITY_DATA_DIR = originalDataDir;
  await fs.rm(tempDir, { recursive: true, force: true });
});

describe('Minecraft server management with isolated storage', () => {
  it('starts with setup incomplete and persists partial settings without losing values', async () => {
    expect(await config.isSetupComplete()).toBe(false);
    await config.saveAppSettings({ defaultRAM: 2, autoBackup: false });
    await config.saveAppSettings({ defaultPort: 25580 });
    expect(await config.getAppSettings()).toMatchObject({ defaultRAM: 2, defaultPort: 25580 });
    await config.completeSetup();
    expect(await config.isSetupComplete()).toBe(true);
  });

  it('creates a manual server, edits files and properties, lists it, then deletes it', async () => {
    // Tests management with a fixture, not Java execution or gameplay.
    const fixture = path.join(tempDir, 'fixture.jar');
    await fs.writeFile(fixture, 'test fixture');
    expect(await lifecycle.createServer('smoke', 'manual', null, 2, 25580, fixture)).toMatchObject({ success: true });
    expect(await config.getServerConfig('smoke')).toMatchObject({ ramGB: 2, port: 25580, status: 'STOPPED' });
    expect(await files.getServerProperties('smoke')).toMatchObject({ success: true, properties: { 'server-port': '25580' } });
    expect(await files.updateServerProperties('smoke', { motd: 'Nodexity test', 'server-port': '25581' })).toMatchObject({ success: true });
    expect(await files.getServerProperties('smoke')).toMatchObject({ properties: { motd: 'Nodexity test', 'server-port': '25581' } });
    expect(await files.writeServerFile('smoke', 'notes.txt', 'round trip')).toMatchObject({ success: true });
    expect(await files.readServerFile('smoke', 'notes.txt')).toMatchObject({ success: true, content: 'round trip' });
    expect(await files.getServerFiles('smoke')).toMatchObject({ success: true });
    expect(await lifecycle.listServers()).toEqual(expect.arrayContaining([expect.objectContaining({ name: 'smoke' })]));
    expect(await lifecycle.deleteServer('smoke')).toMatchObject({ success: true });
    expect(await config.getServerConfig('smoke')).toBeNull();
    await expect(fs.access(path.join(config.SERVERS_DIR, 'smoke'))).rejects.toThrow();
  });

  it('rejects invalid ports and detects occupied ports', async () => {
    expect(await lifecycle.isPortAvailable(0)).toBe(false);
    expect(await lifecycle.isPortAvailable(65536)).toBe(false);
    const listener = net.createServer();
    await new Promise((resolve) => listener.listen(0, '0.0.0.0', resolve));
    try {
      expect(await lifecycle.isPortAvailable(listener.address().port)).toBe(false);
    } finally {
      await new Promise((resolve) => listener.close(resolve));
    }
  });

  it('returns a useful failure when starting a missing server', async () => {
    expect(await lifecycle.startServer('missing')).toMatchObject({ success: false, error: expect.stringContaining('not found') });
  });

  it('rejects an incompatible Java before spawning and keeps the reason', async () => {
    const java = require('./modules/java-runtime');
    const probe = vi.spyOn(java, 'findJava').mockResolvedValue({ selected: null, installed: [{ major: 21, version: '21.0.8', path: 'java' }] });
    try {
      const folder = path.join(config.SERVERS_DIR, 'requires-java25');
      await fs.mkdir(folder, { recursive: true });
      await fs.writeFile(path.join(folder, 'server.jar'), 'fixture');
      await config.saveServerConfig('requires-java25', { path: folder, jarFile: 'server.jar', serverType: 'paper', version: '26.3' });
      expect(await lifecycle.startServer('requires-java25')).toMatchObject({ success: false, error: expect.stringContaining('requires Java 25') });
      expect((await config.getServerConfig('requires-java25')).lastStartError).toContain('Found Java 21');
      expect(lifecycle.getServerProcess('requires-java25')).toBeUndefined();
    } finally { probe.mockRestore(); }
  });

  it('reports an immediate process failure instead of claiming startup succeeded', async () => {
    const java = require('./modules/java-runtime');
    // Node rejects Java's flags immediately, providing a deterministic failed process.
    const probe = vi.spyOn(java, 'findJava').mockResolvedValue({ selected: { path: process.execPath, version: '25', major: 25 }, installed: [] });
    try {
      const folder = path.join(config.SERVERS_DIR, 'bad-start');
      await fs.mkdir(folder, { recursive: true });
      await fs.writeFile(path.join(folder, 'server.jar'), 'fixture');
      await config.saveServerConfig('bad-start', { path: folder, jarFile: 'server.jar', serverType: 'paper', version: '26.3' });
      const result = await lifecycle.startServer('bad-start');
      expect(result.success).toBe(false);
      expect(result.error).toContain('Server exited');
      expect(await config.getServerConfig('bad-start')).toMatchObject({ status: 'STOPPED', lastStartError: expect.stringContaining('Server exited') });
      expect((await lifecycle.getServerLogs('bad-start')).lines.join('\n')).toContain('bad option');
    } finally { probe.mockRestore(); }
  });

  it('normalizes RAM using the production helper', () => {
    expect(config.normalizeRamGB('2.5', 4)).toBe(2.5);
    for (const value of [0, -1, NaN, Infinity, null, undefined, '', 'abc']) {
      expect(config.normalizeRamGB(value, 4)).toBe(4);
    }
  });

  it('formats backup timestamps using the production helper', () => {
    expect(formatBackupTimestamp(new Date(2025, 0, 15, 9, 5, 3))).toBe('20250115-090503');
    expect(formatBackupTimestamp(new Date(2024, 11, 31, 0, 0, 0))).toBe('20241231-000000');
  });
});
