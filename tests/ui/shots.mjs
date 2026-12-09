// Windows: a picture of every screen from one fixed set of made-up data, to compare screens.
//   node --experimental-websocket tests/ui/shots.mjs <empty work folder> <Nodexity.exe> <picture folder>
import fs from "node:fs";
import path from "node:path";
import { open } from "./walk.mjs";

const [root, exe, out] = process.argv.slice(2).map((p) => path.resolve(p));
fs.mkdirSync(out, { recursive: true });
const { app, child, sleep } = await open(root, exe);
const shot = async (name) => {
  await sleep(1500);
  const { data } = await app.send("Page.captureScreenshot", { format: "jpeg", quality: 70 });
  fs.writeFileSync(path.join(out, `${name}.jpg`), Buffer.from(data, "base64"));
  console.log(name);
};
const press = async (label) => {
  const ok = await app.run(`(() => { const want = ${JSON.stringify(label.toLowerCase())};
    const all = [...document.querySelectorAll('button')].filter((b) => !b.disabled && b.offsetParent);
    const b = all.find((b) => b.innerText.trim().toLowerCase() === want) ?? all.filter((b) => b.innerText.toLowerCase().includes(want)).pop();
    b?.click(); return !!b; })()`);
  if (!ok) console.log("no button:", label);
  await sleep(500);
};
try {
  await shot("whats-new");
  await press("close");
  await shot("servers-empty");
  await press("create server");
  await shot("create-choose");
  await press("cancel");
  await app.run(`window.electronAPI.server.createServer('walk','paper','1.21.1',2,25611,null,'walk')`);
  await press("settings");
  await press("servers");
  await shot("servers-one");
  await app.run("document.querySelector('button.world-open').click()");
  await shot("server-overview");
  await press("console");
  await shot("server-console");
  await press("files");
  await shot("server-files");
  await press("game settings");
  await shot("server-properties");
  await press("advanced");
  await shot("server-advanced");
  for (const tab of ["plugins", "worlds", "server settings"]) {
    await press(tab);
    await shot(`server-${tab.replace(" ", "-")}`);
    await press("advanced");
  }
  await press("settings");
  await shot("settings-general");
  for (const tab of ["server defaults", "console", "developer", "about"]) {
    await press(tab);
    await shot(`settings-${tab.replace(" ", "-")}`);
  }
  await press("discord");
  await shot("discord");
  await press("connect tunnels");
  await shot("tunnels");
  await press("collapse");
  await shot("sidebar-collapsed");
} finally {
  child.kill();
  app.close();
}
