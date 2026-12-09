// Clicks through the real screens as a user would. Injected only into a self-test run, whose
// data folder was prepared by tests/selftest/run.mjs with one made-up server called "selftest".
(async () => {
  if (window.__selftest) return;
  window.__selftest = true;
  const invoke = (command, args) => window.__TAURI__.core.invoke(command, args);
  const log = (line) => invoke("selftest_log", { line });
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const all = (selector) => [...document.querySelectorAll(selector)];
  const text = () => document.body.innerText;

  const until = async (what, check, ms = 15000) => {
    const end = Date.now() + ms;
    for (;;) {
      const value = await check();
      if (value) return value;
      if (Date.now() > end) throw new Error(`waited too long for ${what}`);
      await sleep(200);
    }
  };
  // Screen text may be upper-cased by styling, so labels are compared without case.
  const button = (label, exact = true) =>
    all("button").filter((b) => !b.disabled && b.getClientRects().length).find((b) => {
      const own = b.innerText.trim().toLowerCase();
      return exact ? own === label.toLowerCase() : own.includes(label.toLowerCase());
    });
  const click = async (label, exact) => (await until(`the "${label}" button`, () => button(label, exact))).click();
  const type = (element, value) => {
    element.value = value;
    element.dispatchEvent(new Event("input", { bubbles: true }));
  };
  const find = (selector) => until(selector, () => document.querySelector(selector));
  const sees = (needle) => until(`"${needle}" on screen`, () => text().toLowerCase().includes(needle.toLowerCase()));
  const expect = (ok, why) => { if (!ok) throw new Error(why); };
  const read = async (filePath) => (await invoke("read_server_file", { serverName: "selftest", filePath })).content;

  let failures = 0;
  const step = async (name, run) => {
    try {
      await run();
      await log(`PASS ${name}`);
    } catch (e) {
      failures++;
      await log(`FAIL ${name}: ${e.message || e}`);
    }
  };

  // Never click through anything but the made-up server.
  const servers = await invoke("list_servers");
  if (servers.length !== 1 || servers[0].name !== "selftest") {
    await log("FAIL this is not the prepared self-test data; nothing was touched");
    await invoke("selftest_done", { passed: false });
    return;
  }

  await step("the start page shows the parts, and the server list lists the server", async () => {
    await sees("Everything you play");
    await sleep(1000);
    button("close")?.click();
    // The tour opens by itself on a first start: step through it to the end.
    await sees("Welcome to Nodexity");
    for (let i = 0; i < 14; i++) {
      const finished = button("done");
      if (finished) { finished.click(); break; }
      await click("next");
      await sleep(700);
    }
    await until("the tour closed", () => !text().includes("Skip tour"));
    await sees("Minecraft servers");
    await click("minecraft servers", false);
    await sees("Your servers");
    await sees("selftest");
  });

  await step("settings has the patch notes", async () => {
    await click("settings", false);
    await click("about", false);
    await sees("Patch notes");
    await click("home");
    await click("minecraft servers", false);
    (await find("button.world-open")).click();
    await find(".server-tabs button");
    await new Promise((done) => setTimeout(done, 1200));
    for (const tab of document.querySelectorAll(".server-tabs button")) {
      const r = tab.getBoundingClientRect();
      if (!r.width) continue;
      if (document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) !== tab) throw new Error(`something covers the ${tab.innerText} tab`);
    }
    await sees("Console");
  });

  await step("the editor colours a file and keeps its layers together", async () => {
    await click("files");
    await click("config.yml", false);
    await until("coloured text", () => all(".hl-key").length > 2);
    const area = document.querySelector(".code-sheet textarea");
    const line = document.querySelector(".code-line");
    const [a, b] = [getComputedStyle(area), getComputedStyle(line)];
    expect(a.fontFamily === b.fontFamily && a.fontSize === b.fontSize, "the two layers use different fonts");
    expect(area.scrollWidth <= area.clientWidth + 1, `the text box scrolls by itself (${area.scrollWidth}/${area.clientWidth})`);
    expect(area.scrollHeight <= area.clientHeight + 1, "the text box is shorter than its text");
    // The widest coloured line must be as wide as the same text measured in the text box's font.
    const widest = all(".code-line").sort((x, y) => y.textContent.length - x.textContent.length)[0];
    const pen = document.createElement("canvas").getContext("2d");
    pen.font = `${a.fontSize} ${a.fontFamily}`;
    const wanted = pen.measureText(widest.textContent).width;
    const range = document.createRange();
    range.selectNodeContents(widest);
    const drawn = range.getBoundingClientRect().width;
    expect(Math.abs(wanted - drawn) < 4, `a coloured line is ${drawn}px, its text ${wanted}px`);
  });

  await step("find shows and reaches a match", async () => {
    type(await find(".code-find input[type=search]"), "needle");
    await sees("1 of 1");
    await until("the view to scroll to it", () => document.querySelector(".code-scroll").scrollTop > 0);
  });

  await step("a broken file is questioned before it is saved", async () => {
    const before = await read("config.yml");
    await click("edit");
    const area = await find(".code-sheet textarea");
    type(area, "a: [1,\nb: 2\n");
    await click("save");
    await sees("Not valid YAML");
    expect((await read("config.yml")) === before, "the file changed before it was confirmed");
    type(area, "saved: by-selftest\n");
    await click("save", false);
    await until("the file on disk", async () => (await read("config.yml")) === "saved: by-selftest\n");
  });

  await step("game settings show defaults and refuse a bad port", async () => {
    await click("game settings");
    await sees("Default: easy");
    await click("show advanced settings", false);
    type(await find("#property-server-port"), "70000");
    await sees("Enter a port from 1 to 65535");
    expect(!button("save changes"), "save was possible with a bad port");
    type(document.querySelector("#property-server-port"), "25611");
    await click("save changes");
    await until("the saved port", async () => (await read("server.properties")).includes("server-port=25611"));
  });

  await step("plugins show their version and can be turned off", async () => {
    await click("plugins");
    await sees("Version: 4.2.0");
    await sees("A made-up plugin for testing.");
    await click("disable");
    await sees("Disabled");
    await click("enable");
  });

  await step("a world can be backed up", async () => {
    await click("worlds");
    await sees("world");
    await click("back up", false);
    await until("the backup", async () => {
      const reply = await invoke("list_world_backups", { serverName: "selftest", worldName: "world" });
      return reply.backups?.length === 1;
    });
  });

  await step("advanced shows the disk used", async () => {
    await click("advanced");
    await until("a size", () => /Disk used:\s*[\d.]+ (B|KB|MB|GB)/i.test(text()));
  });

  await log(failures ? `DONE with ${failures} failed` : "DONE all passed");
  await invoke("selftest_done", { passed: failures === 0 });
})();
