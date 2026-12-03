// Prepares a throwaway data folder with a made-up server, starts the built app on it and
// prints what its self-test found. Usage: node tests/selftest/run.mjs <app> [work folder]
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const app = path.resolve(process.argv[2] ?? "");
const work = process.argv[3] ? path.resolve(process.argv[3]) : fs.mkdtempSync(path.join(os.tmpdir(), "nodexity-selftest-"));
const data = path.join(work, "data");
const server = path.join(data, "servers", "selftest");
if (!process.argv[2] || !fs.existsSync(app)) {
  console.error("Give the path of the built app.");
  process.exit(2);
}
if (fs.existsSync(data)) {
  console.error(`${data} already exists; give an empty work folder.`);
  process.exit(2);
}
const put = (file, content) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
};
put(path.join(data, "selftest.marker"), "");
put(path.join(data, "servers.json"), JSON.stringify({
  _setupComplete: true,
  _appSettings: { autoBackup: false, showBootSequence: false, serversDirectory: path.join(data, "servers"), backupsDirectory: path.join(data, "backups") },
  selftest: { name: "selftest", path: server, serverType: "paper", version: "1.21.1", ramGB: 1, status: "STOPPED", port: 25610, jarFile: "server.jar" },
}));
const lines = Array.from({ length: 150 }, (_, i) => `  key${i}: value ${i}\n`).join("");
put(path.join(server, "config.yml"), `# a made-up file\nsettings:\n  port: 25565\n  long: "${"wide ".repeat(40)}"\n${lines}  needle: found\n`);
put(path.join(server, "server.properties"), "server-port=25610\ndifficulty=hard\nlevel-name=world\n");
put(path.join(server, "server.jar"), "not a real server");
put(path.join(server, "world", "level.dat"), "made up");
fs.mkdirSync(path.join(server, "plugins"), { recursive: true });
fs.copyFileSync(path.join(here, "Sample.jar"), path.join(server, "plugins", "Sample.jar"));

const child = spawn(app, [], {
  stdio: "inherit",
  env: {
    ...process.env,
    NODEXITY_SELFTEST: "1",
    NODEXITY_DATA_DIR: data,
    WEBVIEW2_USER_DATA_FOLDER: path.join(work, "wv"),
    // No GPU, to keep test runs light. This does not stop overlay hooks (see NODEXITY-NOTES.md).
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--mute-audio --disable-gpu",
  },
});
const limit = setTimeout(() => child.kill(), 240000);
child.on("exit", (code) => {
  clearTimeout(limit);
  const file = path.join(data, "selftest-report.txt");
  const report = fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "";
  console.log(report || "The app wrote no report.");
  const passed = code === 0 && report.includes("DONE all passed");
  console.log(passed ? "Self-test passed." : `Self-test FAILED (exit ${code}). Files are in ${work}`);
  process.exit(passed ? 0 : 1);
});
