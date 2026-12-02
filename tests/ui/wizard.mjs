// Create a server through the wizard by clicking, with a time limit on every call.
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { connect, sleep } from "./cdp.mjs";

const root = path.resolve(process.argv[2]);
const exe = path.resolve(process.argv[3]);
fs.mkdirSync(path.join(root, "data"), { recursive: true });
fs.writeFileSync(path.join(root, "data", "servers.json"), JSON.stringify({ _setupComplete: true,
  _appSettings: { autoBackup: false, showBootSequence: false, defaultRAM: 2, defaultPort: 25611, serversDirectory: path.join(root, "data", "servers") } }));
const child = spawn(exe, [], { stdio: ["ignore", "inherit", "inherit"], env: { ...process.env,
  NODEXITY_DATA_DIR: path.join(root, "data"), NODEXITY_TEST_WINDOW: "1600,-940,1280,800",
  WEBVIEW2_USER_DATA_FOLDER: path.join(root, "wv"),
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--mute-audio --remote-debugging-port=9335" } });
child.on("exit", (code) => console.log("APP EXITED", code, new Date().toISOString()));
const limit = (p, ms, label) => Promise.race([p, sleep(ms).then(() => { throw new Error("no answer: " + label); })]);
let app;
let n = 0;
const step = async (label) => {
  if (label.startsWith("name:")) {
    await app.run(`(() => { const i = document.querySelector('input[placeholder="My Server"]'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(i, ${JSON.stringify(label.slice(5))}); i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
    return sleep(1000);
  }
  if (label === "wait") { await sleep(60000); console.log(await app.run("document.body.innerText.slice(0, 900)")); return; }
  console.log("click", label, await limit(app.click(label), 8000, label), new Date().toISOString());
  await sleep(2500);
  const { data } = await limit(app.send("Page.captureScreenshot", { format: "jpeg", quality: 60 }), 8000, "shot");
  fs.writeFileSync(path.join(root, `${++n}.jpg`), Buffer.from(data, "base64"));
  console.log(n, await limit(app.run("JSON.stringify([...document.querySelectorAll('button')].filter((b) => b.offsetParent && !b.disabled).map((b) => b.innerText.trim().replace(/\\s+/g, ' ').slice(0, 25)).filter(Boolean))"), 8000, "buttons"));
};
try {
  app = await connect(9335);
  await sleep(2000);
  for (const label of process.argv.slice(4)) await step(label);
} catch (e) {
  console.log("FAILED:", e.message);
} finally {
  child.kill();
  app?.close();
  process.exit(0);
}
