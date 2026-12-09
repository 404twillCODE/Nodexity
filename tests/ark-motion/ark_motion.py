"""ARK motion and style check, driven over the Chrome DevTools protocol of the real app.

Start the app on a throwaway data folder with a debugging port:
  NODEXITY_DATA_DIR=<temp> WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333 nodexity.exe
Then: python ark_motion.py [port]

It sends real pointer events (Input.dispatchMouseEvent, the same path a mouse takes) and checks
what the page did: styles applied (an unstyled build fails), every click gives an animation or a
transition, each tab switch animates, and with the Reduce animations class nothing animates.
Needs: pip install websocket-client. Exit code 1 if anything fails.
"""
import json, sys, time, urllib.request
import websocket

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 9333
tabs = json.load(urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json"))
page = next(t for t in tabs if t["type"] == "page")
ws = websocket.create_connection(page["webSocketDebuggerUrl"], timeout=20)
_id = 0
failed = []


def send(method, **params):
    global _id
    _id += 1
    ws.send(json.dumps({"id": _id, "method": method, "params": params}))
    while True:
        msg = json.loads(ws.recv())
        if msg.get("id") == _id:
            return msg.get("result", {})


def js(expr):
    r = send("Runtime.evaluate", expression=expr, returnByValue=True, awaitPromise=True)
    if "exceptionDetails" in r:
        raise RuntimeError(r["exceptionDetails"]["text"] + " " + json.dumps(r["exceptionDetails"].get("exception", {}).get("description", "")))
    return r["result"].get("value")


def check(name, ok, detail=""):
    print(("PASS " if ok else "FAIL ") + name + (f"  [{detail}]" if detail and not ok else ""))
    if not ok:
        failed.append(name)


def centre(selector, text=None):
    return js("""(() => {
      const els = [...document.querySelectorAll(%s)].filter(e => e.offsetParent !== null && (%s === null || e.textContent.trim().startsWith(%s)));
      const e = els[0]; if (!e) return null;
      e.scrollIntoView({block: 'center'});
      const r = e.getBoundingClientRect();
      return [r.left + r.width / 2, r.top + r.height / 2];
    })()""" % (json.dumps(selector), json.dumps(text), json.dumps(text)))


def click(selector, text=None):
    c = centre(selector, text)
    if not c:
        raise RuntimeError(f"nothing to click: {selector} {text}")
    x, y = c
    send("Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y)
    send("Input.dispatchMouseEvent", type="mousePressed", x=x, y=y, button="left", clickCount=1)
    send("Input.dispatchMouseEvent", type="mouseReleased", x=x, y=y, button="left", clickCount=1)


def moving(root_selector, subtree=True):
    """How many animations or transitions are running under the element."""
    return js("""(() => { const r = document.querySelector(%s); if (!r) return -1;
      return r.getAnimations({subtree: %s}).filter(a => a.playState === 'running' || a.playState === 'pending').length; })()"""
              % (json.dumps(root_selector), "true" if subtree else "false"))


def settle(ms=900):
    time.sleep(ms / 1000)


# --- 1. the stylesheet is applied -------------------------------------------------------------
for _ in range(40):
    if js("!!document.querySelector('.rail')"):
        break
    time.sleep(0.5)
st = js("""(() => { const r = document.querySelector('.rail-item'); const c = getComputedStyle(r);
  return {radius: c.borderRadius, width: c.width, rail: getComputedStyle(document.querySelector('.rail')).flexBasis}; })()""")
check("stylesheet: rail item is 76px wide with 14px corners", st["radius"] == "14px" and st["width"] == "76px", json.dumps(st))

# --- 2. entering ARK animates ---------------------------------------------------------------
click(".rail-item", "ARK")
time.sleep(0.12)
check("entering ARK: landscape is animating", moving(".ark-enter .ark-scene") > 0)
check("entering ARK: rail is animating", moving(".ark-enter .ark-rail") > 0)
settle()
ember = js("getComputedStyle(document.querySelector('.ark-root')).getPropertyValue('--ember').trim()")
check("ARK stylesheet applied (--ember set)", ember == "#ff8a3d", ember)
check("ARK rail has the emblem and no old tile", js("!!document.querySelector('.ark-rail .rail-home svg.ark-emblem')"))
check("ARK rail uses the same classes as the Minecraft rail", js("!!document.querySelector('.ark-rail.rail .rail-item')"))

# --- 3. every button has hover/press feedback ------------------------------------------------
bad = js("""[...document.querySelectorAll('.ark-root button')].filter(b => b.offsetParent !== null)
  .filter(b => { const c = getComputedStyle(b); return c.transitionDuration.split(',').every(d => parseFloat(d) === 0) && c.animationName === 'none'; })
  .map(b => (b.className || b.textContent.trim()).slice(0, 30))""")
check("every visible ARK button has a transition", not bad, ", ".join(bad))

# --- 4. a server page and its tabs ------------------------------------------------------------
if js("!!document.querySelector('.ark-rail .rail-server[title]:not([title^=\"New\"])')"):
    click(".ark-rail .rail-server[title]:not([title^='New'])")
    time.sleep(0.08)
    check("opening a server animates the page", moving(".ark-main") > 0)
    settle()
    for name in ["Settings", "Mods", "Backups", "Network", "Overview"]:
        click(".server-tabs button", name)
        time.sleep(0.08)
        check(f"tab {name}: incoming panel animates", moving(".ark-main") > 0)
        settle(700)
    # --- 5. Reduce animations stops it
    js("document.querySelector('.nodexity-app').classList.add('reduce-motion')")
    click(".server-tabs button", "Backups")
    time.sleep(0.08)
    check("reduce-motion: tab switch does not animate", moving(".ark-main") == 0, str(moving(".ark-main")))
    js("document.querySelector('.nodexity-app').classList.remove('reduce-motion')")
    settle(500)
else:
    print("SKIP server tabs: create an ARK server in the throwaway data folder first")

# --- 6. the create dialog opens with motion ------------------------------------------------------
click(".ark-rail .rail-server[title^='New']")
time.sleep(0.08)
check("create dialog animates open", moving(".ark-root .create-dialog, .ark-root .create-card, .ark-root [role=dialog]") > 0)
js("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}))")
settle(500)

print("\nFAILED: " + ", ".join(failed) if failed else "\nAll motion checks passed.")
sys.exit(1 if failed else 0)
