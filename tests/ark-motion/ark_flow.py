"""Functional pass over ARK in the real app (DevTools pointer events): start, console, stop, backup, create-from-overlay.
Needs a throwaway data folder with one installed ARK server (fake server programs are fine). python ark_flow.py [port]"""
import sys, time, json
port = sys.argv[1] if len(sys.argv) > 1 else '9444'
sys.argv = ['x', port]
exec(open(__import__('os').path.join(__import__('os').path.dirname(__import__('os').path.abspath(__file__)), 'ark_motion.py'), encoding='utf-8').read().split('# --- 1.')[0])
def wait(expr, secs=25):
    for _ in range(int(secs * 2)):
        if js(expr): return True
        time.sleep(0.5)
    return False
if not js("!!document.querySelector('.ark-root')?.offsetParent"):
    click(".rail-item", "ARK"); time.sleep(1.2)
click(".ark-rail .rail-server[title]:not([title^='New'])"); time.sleep(1)
click(".server-tabs button", "Overview"); time.sleep(.8)
check("server is stopped to begin with", wait("!!document.querySelector('.banner-state')?.innerText.match(/Stopped/)", 8))
click(".banner-actions button", "Start")
check("Start: reaches Running", wait("!!document.querySelector('.banner-state')?.innerText.match(/Running/)", 40))
js("""(() => { const i = document.querySelector('.ark-p-console input'); i.focus(); })()""")
send("Input.insertText", text="ListPlayers")
send("Input.dispatchKeyEvent", type="keyDown", key="Enter", code="Enter", windowsVirtualKeyCode=13)
send("Input.dispatchKeyEvent", type="keyUp", key="Enter", code="Enter", windowsVirtualKeyCode=13)
check("console: command answered", wait("document.querySelector('.ark-p-console')?.innerText.includes('ListPlayers')", 15))
click(".banner-actions button", "Stop")
check("Stop: reaches Stopped", wait("!!document.querySelector('.banner-state')?.innerText.match(/Stopped/)", 60))
click(".server-tabs button", "Backups"); time.sleep(1)
before = js("document.querySelectorAll('.ark-card .ark-row, .ark-card li, .ark-card tr').length")
click(".ark-card button", "Back up now"); time.sleep(.15)
check("Back up now: toast", wait("!!document.querySelector('.ark-toast')", 6))
check("Back up now: list grows", wait("document.querySelectorAll('.ark-card .ark-row, .ark-card li, .ark-card tr').length > %d" % before, 8))
click(".ark-rail .rail-pages .rail-item", "Settings"); time.sleep(.8)
check("overlay open before creating", js("!!document.querySelector('.ark-overlay')"))
click(".ark-rail .rail-server[title^='New']"); time.sleep(.8)
check("+ New from an overlay opens the create dialog", js("!!document.querySelector('.ark-root .create-layer')"))
check("+ New from an overlay also closes the overlay", js("!document.querySelector('.ark-overlay')"))
js("window.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true}))"); time.sleep(.6)
print("\nFAILED: " + ", ".join(failed) if failed else "\nFlow passed.")
sys.exit(1 if failed else 0)
