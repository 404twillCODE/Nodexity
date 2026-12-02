// PaperMC Fill v3: https://docs.papermc.io/misc/downloads-service/
const API = 'https://fill.papermc.io/v3/projects';
const USER_AGENT = 'Nodexity/0.1.0 (https://github.com/404twillCODE/Nodexity)';

async function requestJson(endpoint) {
  const response = await fetch(`${API}/${endpoint}`, {
    headers: { 'User-Agent': USER_AGENT },
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) throw new Error(`PaperMC request failed (${response.status})`);
  const data = await response.json();
  if (data.ok === false) throw new Error(data.message || 'PaperMC request failed');
  return data;
}

async function getVersions(project) {
  const data = await requestJson(project);
  if (!data.versions || typeof data.versions !== 'object') {
    throw new Error(`Invalid PaperMC version response for ${project}`);
  }
  const versions = Object.values(data.versions).flat();
  return versions.filter((version) => /^\d+(\.\d+)+$/.test(version)).sort((a, b) =>
    b.localeCompare(a, undefined, { numeric: true }));
}

async function getBuild(project, version) {
  const builds = await requestJson(`${project}/versions/${encodeURIComponent(version)}/builds`);
  if (!Array.isArray(builds)) throw new Error(`Invalid PaperMC build response for ${project}`);
  const build = builds
    .filter((entry) => ['STABLE', 'RECOMMENDED'].includes(entry.channel))
    .sort((a, b) => b.id - a.id)[0];
  if (!build) throw new Error(`No stable ${project} build available for ${version}`);
  return build.id;
}

async function getDownload(project, version, build) {
  const data = await requestJson(`${project}/versions/${encodeURIComponent(version)}/builds/${build}`);
  const download = data.downloads?.['server:default'];
  if (!download?.name || !download?.url?.startsWith('https://')) {
    throw new Error(`No server download available for ${project} ${version} build ${build}`);
  }
  return download;
}

module.exports = { getVersions, getBuild, getDownload };
