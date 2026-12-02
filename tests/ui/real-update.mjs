// Windows: a throwaway copy labelled 0.2.9 updates itself from the real GitHub release.
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { connect, sleep } from "./cdp.mjs";

const root = path.resolve(process.argv[2]);
const exe = path.join(root, "Nodexity.exe");
fs.mkdirSync(path.join(root, "data"), { recursive: true });
fs.writeFileSync(path.join(root, "data", "servers.json"), JSON.stringify({
  _setupComplete: true,
  _appSettings: { autoBackup: false, showBootSequence: false, serversDirectory: path.join(root, "data", "servers") },
}));
const env = { ...process.env, NODEXITY_DATA_DIR: path.join(root, "data"), NODEXITY_TEST_WINDOW: "1600,-940,1280,800",
  WEBVIEW2_USER_DATA_FOLDER: path.join(root, "wv"),
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--mute-audio --remote-debugging-port=9333" };
delete env.NODEXITY_UPDATE_FEED;
const hash = () => crypto.createHash("sha256").update(fs.readFileSync(exe)).digest("hex");
const mine = () => execFileSync("powershell", ["-NoProfile", "-Command",
  `Get-Process | Where-Object { $_.Path -like '${exe}*' } | ForEach-Object { $_.Id }`]).toString().split(/\s+/).filter(Boolean).map(Number);

const first = spawn(exe, [], { env, stdio: "ignore" });
try {
  let app = await connect();
  await app.waitFor("Nodexity 0.3.0 is ready", 30000);
  console.log("update offered from real GitHub");
  await app.click("update now");
  app.close();
  for (let i = 0; i < 360 && first.exitCode === null; i++) await sleep(500);
  console.log("old copy exited:", first.exitCode);
  await sleep(20000);
  console.log("exe now matches published 0.3.0:", hash() === "399faaa2b46ec81e0206d27ad1a42aef7b87a97088f0623e546aa8eb8dae8846");
  console.log("new copy running:", mine().length);
  console.log("old file removed:", !fs.existsSync(exe + ".old"));
  app = await connect();
  await app.waitFor("What's new", 20000);
  console.log("What's new after update:", (await app.text()).includes("0.3.0"));
  app.close();
} catch (e) {
  console.log("FAILED:", e.message);
} finally {
  for (const pid of mine()) process.kill(pid);
}
