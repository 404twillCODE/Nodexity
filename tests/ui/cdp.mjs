// Drives the app's own page through WebView2 remote debugging. Test helper only.
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function connect(port = 9333) {
  let page;
  for (let i = 0; i < 120 && !page; i++) {
    await sleep(500);
    page = await fetch(`http://127.0.0.1:${port}/json`)
      .then((r) => r.json())
      .then((l) => l.find((t) => t.type === "page" && t.url.includes("tauri.localhost")))
      .catch(() => null);
  }
  if (!page) throw new Error("no page");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = no; });
  let id = 0;
  const waiting = new Map();
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    waiting.get(d.id)?.(d.result);
  };
  const send = (method, params = {}) =>
    new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  const run = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description);
    return r.result.value;
  };
  const text = () => run("document.body.innerText");
  const waitFor = async (needle, ms = 30000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      if ((await text()).includes(needle)) return true;
      await sleep(300);
    }
    throw new Error(`never saw "${needle}"; page:\n${(await text()).slice(0, 800)}`);
  };
  // Clicks the last enabled button whose text contains the label (dialogs are last).
  const click = (label) =>
    run(`(() => { const b = [...document.querySelectorAll('button')].filter((b) => !b.disabled && b.innerText.toLowerCase().includes(${JSON.stringify(label.toLowerCase())})).pop();
      if (!b) return false; b.click(); return true; })()`);
  return { send, run, text, waitFor, click, close: () => ws.close() };
}
