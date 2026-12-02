import path from "node:path";
import { open } from "./walk.mjs";

const { app, child, sleep } = await open(path.resolve(process.argv[2]), path.resolve(process.argv[3]));
const box = () => app.run(`(() => { const d = document.querySelector('.app-confirm-dialog .system-card'); if (!d) return null; const r = d.getBoundingClientRect();
  return { top: Math.round(r.top), bottom: Math.round(r.bottom), window: innerHeight, onScreen: r.top >= 0 && r.bottom <= innerHeight }; })()`);
try {
  await sleep(1500);
  console.log("what's new dialog:", JSON.stringify(await box()));
} finally {
  child.kill();
  app.close();
}
