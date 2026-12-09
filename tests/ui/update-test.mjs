// Windows: a copy of the app updates itself from a local stand-in for GitHub.
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import crypto from "node:crypto";
import { connect, sleep } from "./cdp.mjs";

const root = path.resolve(process.argv[2]);
const built = path.resolve(process.argv[3]);
const exe = path.join(root, "app", "Nodexity.exe");
fs.mkdirSync(path.join(root, "app"), { recursive: true });
fs.mkdirSync(path.join(root, "data"), { recursive: true });
fs.copyFileSync(built, exe);
const next = Buffer.concat([fs.readFileSync(built), Buffer.from("newer-build")]);
fs.writeFileSync(path.join(root, "data", "servers.json"), JSON.stringify({
  _setupComplete: true,
  _appSettings: { autoBackup: false, showBootSequence: false, serversDirectory: path.join(root, "data", "servers") },
}));

const server = http.createServer((req, res) => {
  const base = `http://127.0.0.1:${server.address().port}`;
  if (req.url === "/latest") {
    res.end(JSON.stringify({ tag_name: "v9.9.9", assets: [{ name: "Nodexity.exe", size: next.length,
      digest: "sha256:" + crypto.createHash("sha256").update(next).digest("hex"), browser_download_url: `${base}/Nodexity.exe` }] }));
  } else res.end(next);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));

const env = {
  ...process.env,
  NODEXITY_DATA_DIR: path.join(root, "data"),
  NODEXITY_UPDATE_FEED: `http://127.0.0.1:${server.address().port}/latest`,
  NODEXITY_TEST_WINDOW: "1600,-940,1280,800",
  WEBVIEW2_USER_DATA_FOLDER: path.join(root, "wv"),
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--mute-audio --remote-debugging-port=9333",
};
const mine = () => execFileSync("powershell", ["-NoProfile", "-Command",
  `Get-Process | Where-Object { $_.Path -eq '${exe}' } | ForEach-Object { $_.Id }`]).toString().split(/\s+/).filter(Boolean).map(Number);

const first = spawn(exe, [], { env, stdio: "ignore" });
try {
  let app = await connect();
  await app.waitFor("What's new");
  console.log("What's new shown:", (await app.text()).includes("Version 0.2.0"));
  await app.click("close");
  await app.waitFor("Nodexity 9.9.9 is ready", 20000);
  console.log("update offered");
  await app.click("update now");
  app.close();
  for (let i = 0; i < 60 && first.exitCode === null; i++) await sleep(500);
  console.log("old copy exited:", first.exitCode);
  await sleep(15000);
  console.log("exe replaced:", fs.readFileSync(exe).equals(next));
  console.log("new copy running:", mine().length);
  console.log("old file removed:", !fs.existsSync(exe + ".old"));
  app = await connect();
  await app.waitFor("Your servers");
  console.log("What's new not repeated:", !(await app.text()).includes("What's new"));
  await app.waitFor("Nodexity 9.9.9 is ready", 20000);
  await app.click("later");
  await app.click("settings");
  await sleep(2000);
  console.log("About clicked:", await app.click("about"));
  await app.waitFor("PATCH NOTES", 5000).catch(() => app.waitFor("Patch notes", 5000));
  await app.click("patch notes");
  await app.waitFor("Version 0.1.0", 5000);
  console.log("Patch notes button lists versions: true");
  app.close();
} finally {
  for (const pid of mine()) process.kill(pid);
  server.close();
}
