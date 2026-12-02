import { afterEach, describe, expect, it, vi } from 'vitest';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const papermc = require('./modules/papermc');

function respond(data, status = 200) {
  const mock = vi.fn().mockResolvedValue({ ok: status === 200, status, json: async () => data });
  vi.stubGlobal('fetch', mock);
  return mock;
}

afterEach(() => vi.unstubAllGlobals());

describe('PaperMC Fill v3', () => {
  it('flattens grouped versions and sorts numerically, newest first', async () => {
    const fetch = respond({ versions: { '1.21': ['1.21.9', '1.21.10'], '26.3': ['26.3', '26.3-rc-3'] } });
    expect(await papermc.getVersions('paper')).toEqual(['26.3', '1.21.10', '1.21.9']);
    expect(fetch).toHaveBeenCalledWith('https://fill.papermc.io/v3/projects/paper', expect.objectContaining({
      headers: { 'User-Agent': expect.stringContaining('https://github.com/404twillCODE/Nodexity') },
    }));
  });

  it('selects the latest stable build without choosing experimental builds', async () => {
    respond([{ id: 9, channel: 'ALPHA' }, { id: 7, channel: 'STABLE' }, { id: 8, channel: 'RECOMMENDED' }]);
    expect(await papermc.getBuild('velocity', '3.4.0')).toBe(8);
  });

  it('rejects versions with no stable builds', async () => {
    respond([{ id: 9, channel: 'ALPHA' }]);
    await expect(papermc.getBuild('paper', 'test')).rejects.toThrow('No stable');
  });

  it('uses the server download name and URL supplied by the API', async () => {
    const download = { name: 'actual-name.jar', url: 'https://fill-data.papermc.io/server.jar' };
    respond({ downloads: { 'server:default': download } });
    expect(await papermc.getDownload('paper', '1.21.4', 232)).toEqual(download);
  });

  it('reports HTTP errors instead of silently returning an empty list', async () => {
    respond({}, 503);
    await expect(papermc.getVersions('paper')).rejects.toThrow('503');
  });

  it('rejects malformed version responses and missing downloads', async () => {
    respond({});
    await expect(papermc.getVersions('paper')).rejects.toThrow('Invalid');
    await expect(papermc.getDownload('paper', 'test', 1)).rejects.toThrow('No server download');
  });
});
