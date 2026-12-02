const { execFile } = require('child_process');
const path = require('path');
const config = require('./config');

function parseJavaVersion(output) {
  const match = String(output).match(/(?:openjdk|java)\s+(?:version\s+)?"?(\d+(?:\.\d+)*(?:[-+][^\s"]+)?)/i);
  if (!match) return null;
  const version = match[1];
  const parts = version.split(/[.\-+]/).map(Number);
  const major = parts[0] === 1 ? parts[1] : parts[0];
  return Number.isInteger(major) && major > 0 ? { version, major } : null;
}

function requiredJavaMajor(server = {}) {
  const type = String(server.serverType || '').toLowerCase();
  const version = String(server.version || '');
  if (!/^\d/.test(version) || type === 'manual') return 0;
  const [major, minor = 0, patch = 0] = version.split('.').map(Number);
  if (type === 'velocity') return major >= 4 ? 25 : major === 3 && minor >= 4 ? 21 : 17;
  if (type === 'waterfall' || type === 'bungeecord') return 11;
  if (major >= 26) return 25;
  if (major === 1 && (minor >= 21 || (minor === 20 && patch >= 5))) return 21;
  if (major === 1 && minor >= 18) return 17;
  if (major === 1 && minor === 17) return 16;
  return 8;
}

function probeJava(command) {
  return new Promise((resolve) => {
    execFile(command, ['-version'], { timeout: 8000, windowsHide: true }, (error, stdout, stderr) => {
      const parsed = parseJavaVersion(`${stdout || ''}\n${stderr || ''}`);
      resolve(!error && parsed ? { ...parsed, path: command } : null);
    });
  });
}

function chooseRuntime(runtimes, minimum = 0, preferLatest = false) {
  const compatible = runtimes.filter((runtime) => runtime && runtime.major >= minimum);
  compatible.sort((a, b) => preferLatest ? b.major - a.major : a.major - b.major);
  return compatible[0] || null;
}

async function detectRuntimes() {
  const settings = await config.getAppSettings();
  const binary = process.platform === 'win32' ? 'java.exe' : 'java';
  const candidates = [
    typeof settings.javaPath === 'string' ? settings.javaPath : null,
    'java',
    process.env.JAVA_HOME ? path.join(process.env.JAVA_HOME, 'bin', binary) : null,
    path.join(config.NODEXITY_DIR, 'runtimes', 'java-25', 'bin', binary),
    path.join(config.NODEXITY_DIR, 'runtimes', 'java-21', 'bin', binary),
  ];
  return (await Promise.all([...new Set(candidates.filter(Boolean))].map(probeJava))).filter(Boolean);
}

async function findJava(minimum = 0, preferLatest = false) {
  const runtimes = await detectRuntimes();
  return { selected: chooseRuntime(runtimes, minimum, preferLatest), installed: runtimes };
}

module.exports = { parseJavaVersion, requiredJavaMajor, probeJava, chooseRuntime, findJava };
