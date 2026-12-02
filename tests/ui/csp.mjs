import path from "node:path";
import { open } from "./walk.mjs";

const { app, child, sleep } = await open(path.resolve(process.argv[2]), path.resolve(process.argv[3]));
try {
  await app.run(`window.__blocked = []; addEventListener('securitypolicyviolation', (e) => __blocked.push(e.violatedDirective + ' ' + e.blockedURI))`);
  for (const tab of ["settings", "discord", "connect tunnels", "servers", "create server"]) {
    await app.click(tab);
    await sleep(1200);
  }
  console.log(await app.run(`JSON.stringify({ blocked: __blocked, fonts: [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family),
    bodyFont: getComputedStyle(document.body).fontFamily, ipc: await window.electronAPI.server.getAppSettings().then((s) => !!s) })`.replace("JSON.stringify(", "(async () => JSON.stringify(") + ")()"));
  console.log((await app.text()).slice(0, 600));
} finally {
  app.close();
  child.kill();
}
