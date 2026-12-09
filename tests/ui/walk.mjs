// Windows: opens the built app on throwaway data and keeps a CDP session for checks.
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { connect, sleep } from "./cdp.mjs";

export async function open(root, exe) {
  fs.mkdirSync(path.join(root, "data"), { recursive: true });
  const file = path.join(root, "data", "servers.json");
  if (!fs.existsSync(file)) {
    fs.writeFileSync(file, JSON.stringify({ _setupComplete: true, _appSettings: { autoBackup: false, showBootSequence: false,
      serversDirectory: path.join(root, "data", "servers"), backupsDirectory: path.join(root, "data", "backups") } }));
  }
  const child = spawn(exe, [], { stdio: "ignore", env: { ...process.env,
    NODEXITY_DATA_DIR: path.join(root, "data"),
    NODEXITY_TEST_WINDOW: "1600,-940,1280,800",
    WEBVIEW2_USER_DATA_FOLDER: path.join(root, "wv"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--mute-audio --remote-debugging-port=9333" } });
  const app = await connect();
  // Wait for the real page first: anything injected while it is still loading is lost.
  await app.waitFor("Your servers");
  // The helpers below call the backend through the names the old screens used.
  await app.run(fs.readFileSync(new URL("./api-shim.js", import.meta.url), "utf8"));
  return { app, child, sleep };
}
