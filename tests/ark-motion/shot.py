import sys, base64
out = sys.argv[1]; sys.argv = ['x', sys.argv[2] if len(sys.argv) > 2 else '9444']
exec(open('ark_motion.py', encoding='utf-8').read().split('# --- 1.')[0])
r = send("Page.captureScreenshot", format="png")
open(out, 'wb').write(base64.b64decode(r['data']))
