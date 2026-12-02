// Windows: first run from an empty data folder, by clicking, with screenshots.
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { connect, sleep } from "./cdp.mjs";

const root = path.resolve(process.argv[2]);
const exe = path.resolve(process.argv[3]);
const step = process.argv[4] || "";
fs.mkdirSync(path.join(root, "data"), { recursive: true });
const child = spawn(exe, [], { stdio: "ignore", detached: true, env: { ...process.env,
  NODEXITY_DATA_DIR: path.join(root, "data"), NODEXITY_TEST_WINDOW: "1600,-940,1280,800",
  WEBVIEW2_USER_DATA_FOLDER: path.join(root, "wv"),
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--mute-audio --remote-debugging-port=9334" } });

const app = await connect(9334);
let n = 0;
const shot = async (name) => {
  await sleep(1500);
  const { data } = await app.send("Page.captureScreenshot", { format: "jpeg", quality: 60 });
  fs.writeFileSync(path.join(root, `${++n}-${name}.jpg`), Buffer.from(data, "base64"));
  const buttons = await app.run("[...document.querySelectorAll('button')].filter((b) => b.offsetParent && !b.disabled).map((b) => b.innerText.trim().replace(/\\s+/g, ' ').slice(0, 30)).filter(Boolean)");
  console.log(`--- ${n}-${name}: buttons: ${JSON.stringify(buttons)}`);
};
// Waits for steps from a file, so the walk can be steered without restarting the app.
try {
  await shot("start");
  const queue = path.join(root, "steps.txt");
  let done = 0;
  const end = Date.now() + 20 * 60 * 1000;
  while (Date.now() < end) {
    const lines = fs.existsSync(queue) ? fs.readFileSync(queue, "utf8").split("\n").filter(Boolean) : [];
    if (lines.length <= done) { await sleep(500); continue; }
    const line = lines[done++];
    if (line === "quit") break;
    const [verb, ...rest] = line.split(" ");
    const arg = rest.join(" ");
    try {
      if (verb === "click") console.log(line, "->", await app.click(arg));
      else if (verb === "js") console.log(line.slice(0, 60), "->", JSON.stringify(await app.run(arg)));
      else if (verb === "shot") await shot(arg);
    } catch (e) { console.log(line, "FAILED", String(e.message).slice(0, 300)); }
  }
} finally {
  child.kill();
  app.close();
}
