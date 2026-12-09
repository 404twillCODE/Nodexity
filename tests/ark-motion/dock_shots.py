import sys, base64, os
port, outdir = sys.argv[1], sys.argv[2]
sys.argv = ['x', port]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'ark_motion.py'), encoding='utf-8').read().split('# --- 1.')[0])
send("Emulation.setDeviceMetricsOverride", width=1200, height=700, deviceScaleFactor=1, mobile=False)
def shot(name):
    time.sleep(1.0)
    open(os.path.join(outdir, f"{name}.png"), 'wb').write(base64.b64decode(send("Page.captureScreenshot", format="png")['data']))
for label in ["Tunnels", "Discord", "Settings"]:
    click(".ark-rail .rail-pages .rail-item", label); shot("dock-" + label.lower())
    print(label, "overlay shown:", js("!!document.querySelector('.ark-overlay')"), "current:", js("[...document.querySelectorAll('.ark-rail [aria-current]')].map(e=>e.innerText.trim())"))
click(".ark-rail .rail-server[title]:not([title^='New'])"); time.sleep(.8)
print("after server click, overlay:", js("!!document.querySelector('.ark-overlay')"))
send("Emulation.clearDeviceMetricsOverride")
