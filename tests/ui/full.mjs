import fs from "node:fs";
import path from "node:path";
import { open } from "./walk.mjs";

const root = path.resolve(process.argv[2]);
const { app, child, sleep } = await open(root, path.resolve(process.argv[3]));
const api = (call) => app.run(`window.electronAPI.server.${call}`);
const say = (...a) => console.log(...a);
const until = async (test, ms, label) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await test()) return true;
    await sleep(1000);
  }
  throw new Error(`timed out: ${label}\n${(await app.text()).slice(0, 1500)}`);
};
const status = async () => (await api("listServers()")).find((s) => s.id === "walk")?.status;
try {
  await app.run("window.__errors = []; addEventListener('unhandledrejection', (e) => __errors.push(String(e.reason))); const old = console.error; console.error = (...a) => { __errors.push(a.map(String).join(' ')); old(...a); }");
  await app.click("close"); // What's new
  const port = await api("findAvailablePort(25600)");
  const versions = await api("getPaperVersions()");
  const version = versions.includes("1.21.1") ? "1.21.1" : versions[0];
  const made = await api(`createServer('walk','paper','${version}',2,${port},null,'walk')`);
  say("create paper", version, made.success, made.error ?? "");
  await app.click("settings"); await sleep(500); await app.click("servers");
  await app.waitFor("Manage server", 20000);
  await app.click("manage server");
  await app.waitFor("Console", 10000);
  await sleep(1000);
  say("start clicked", await app.click("start"));
  await until(async () => (await status()) === "RUNNING", 300000, "RUNNING");
  say("server running: true");
  await app.click("console");
  await app.waitFor("Done (", 20000);
  say("console shows Done: true; 'Done (' lines:", (await app.text()).split("Done (").length - 1);
  await until(() => app.run(`!!document.querySelector('input[placeholder^="Enter command"]')`), 20000, "command box");
  await app.run(`(() => { const i = document.querySelector('input[placeholder^="Enter command"]'); i.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(i, "say walk-hello"); i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
  await sleep(500);
  await app.run(`document.querySelector('input[placeholder^="Enter command"]').form.requestSubmit()`);
  await app.waitFor("[Server] walk-hello", 20000);
  say("command reply shown; times:", (await app.text()).split("[Server] walk-hello").length - 1);
  say("usage while running:", JSON.stringify((await api("getAllServersUsage()")).serverUsages.walk));
  await app.run(`[...document.querySelectorAll("button")].find((b) => b.innerText.trim().toLowerCase() === "stop").click()`);
  await sleep(500);
  await until(async () => (await status()) === "STOPPED", 90000, "STOPPED");
  say("stopped: true");

  say("plugin install:", JSON.stringify(await api(`installModrinthPlugin('walk','luckperms','${version}')`)).slice(0, 90));
  const plugins = (await api("listPlugins('walk')")).plugins;
  say("plugins:", plugins.map((p) => p.name));
  await app.click("advanced"); await sleep(800); await app.click("plugins"); await app.waitFor("LuckPerms", 10000); say("plugin shown in UI: true");
  say("plugin delete:", (await api(`deletePlugin('walk','${plugins[0].name}')`)).success);
  const worlds = (await api("listWorlds('walk')")).worlds.map((w) => w.name);
  say("worlds:", worlds);
  await app.click("worlds"); await app.waitFor(worlds[0], 10000);
  say("world delete:", (await api(`deleteWorld('walk','${worlds.at(-1)}')`)).success);
  say("properties:", (await api("updateServerProperties('walk',{motd:'walk test'})")).success,
    (await api("getServerProperties('walk')")).properties.motd);
  await app.run(`[...document.querySelectorAll("button")].find((b) => b.innerText.trim().toLowerCase() === "files").click()`); await app.waitFor("server.properties", 10000); say("files shown: true");
  await app.click("game settings"); await sleep(1500); say("game settings shows motd:", (await app.run("[...document.querySelectorAll('input,textarea')].some((i) => i.value === 'walk test')")));
  const level = (await api("getServerFiles('walk','')")).items.find((i) => i.name === worlds[0]) && `${worlds[0]}/level.dat`;
  const nbt = await api(`readServerFileNbt('walk','${level}')`);
  say("nbt read:", nbt.success, nbt.type);
  say("nbt write:", (await app.run(`(async () => { const s = window.electronAPI.server; const r = await s.readServerFileNbt('walk','${level}');
    return (await s.writeServerFileNbt('walk','${level}', r.parsed)).success; })()`)));

  await api("startServer('walk',2)");
  await until(async () => (await status()) === "RUNNING", 200000, "second start (after saving level.dat)");
  say("server starts again after NBT save: true");
  await app.run("window.electronAPI.windowControls.close()");
  await app.waitFor("All servers will stop", 10000);
  say("close prompt shown: true");
  await app.click("close");
  await until(async () => child.exitCode !== null, 60000, "app exit");
  say("app exited:", child.exitCode);
  const stored = JSON.parse(fs.readFileSync(path.join(root, "data", "servers.json"), "utf8")).walk;
  say("stored status after quit:", stored.status, "pid:", stored.pid ?? "none");
} catch (e) {
  console.log("FAILED:", String(e.message).slice(0, 1800));
} finally {
  try { say("page errors:", child.exitCode === null ? await app.run("window.__errors.slice(0,8)") : "(app closed)"); } catch {}
  if (child.exitCode === null) { try { await api("killServer('walk')"); } catch {} child.kill(); }
  app.close();
}
