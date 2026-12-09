"""Screenshots of every ARK screen at a given size, over DevTools: python tour_shots.py <port> <outdir> [WxH]"""
import sys, base64, os
port, outdir = sys.argv[1], sys.argv[2]
size = sys.argv[3] if len(sys.argv) > 3 else "1200x700"
sys.argv = ['x', port]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'ark_motion.py'), encoding='utf-8').read().split('# --- 1.')[0])
w, h = map(int, size.split('x'))
send("Emulation.setDeviceMetricsOverride", width=w, height=h, deviceScaleFactor=1, mobile=False)
os.makedirs(outdir, exist_ok=True)
def shot(name):
    time.sleep(0.9)
    r = send("Page.captureScreenshot", format="png")
    open(os.path.join(outdir, f"{name}.png"), 'wb').write(base64.b64decode(r['data']))
if centre("button", "Skip tour"):
    click("button", "Skip tour"); time.sleep(.6)
if not js("!!document.querySelector('.ark-root')?.offsetParent"):
    click(".rail-item", "ARK"); time.sleep(1.2)
click(".ark-rail .rail-home"); shot("01-home")
click(".ark-rail .rail-server[title]:not([title^='New'])"); shot("02-overview")
for i, name in enumerate(["Settings", "Mods", "Backups", "Network"]):
    click(".server-tabs button", name); shot(f"0{3+i}-{name.lower()}")
click(".server-tabs button", "Settings"); time.sleep(.5)
js("document.querySelector('.ark-main .custom-scrollbar, .ark-main [class*=settings]')?.scrollTo(0, 99999)"); shot("07-settings-bottom")
click(".ark-rail .rail-server[title^='New']"); shot("08-create")
send("Emulation.clearDeviceMetricsOverride")
