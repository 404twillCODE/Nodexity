// Operating-system screenshots (what is really on screen, not just the page),
// with a Playwright page screenshot as a fallback.
import { execFile } from 'node:child_process';
import fs from 'node:fs';

function run(cmd, args, timeout = 20000) {
  return new Promise((resolve, reject) => {
    execFile(cmd, args, { timeout, windowsHide: true }, (err, stdout, stderr) => {
      if (err) reject(new Error(`${cmd} failed: ${err.message} ${stderr || ''}`.trim()));
      else resolve(stdout);
    });
  });
}

function windowsCapture(file, bounds) {
  const b = bounds || { x: 0, y: 0, width: 0, height: 0 };
  const ps = `
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$w=${Math.round(b.width)}; $h=${Math.round(b.height)}; $x=${Math.round(b.x)}; $y=${Math.round(b.y)}
if ($w -le 0 -or $h -le 0) { $r=[System.Windows.Forms.SystemInformation]::VirtualScreen; $x=$r.X; $y=$r.Y; $w=$r.Width; $h=$r.Height }
$bmp = New-Object System.Drawing.Bitmap $w, $h
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($x, $y, 0, 0, $bmp.Size)
$bmp.Save('${file.replace(/'/g, "''")}', [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()`;
  return run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', ps]);
}

/**
 * Takes an OS-level screenshot. On Windows it captures the app window's
 * rectangle (or the whole virtual screen in CI). Returns how it was taken.
 */
export async function osScreenshot(file, { bounds, page, wholeScreen = false } = {}) {
  try {
    if (process.platform === 'win32') {
      await windowsCapture(file, wholeScreen ? null : bounds);
    } else if (process.platform === 'darwin') {
      // -x: no shutter sound. Needs Screen Recording permission outside CI.
      await run('screencapture', ['-x', '-t', 'png', file]);
    } else {
      if (!process.env.DISPLAY) throw new Error('no DISPLAY');
      await run('import', ['-window', 'root', file]);
    }
    if (!fs.existsSync(file) || fs.statSync(file).size < 1000) throw new Error('empty capture');
    return 'os';
  } catch (err) {
    if (page) {
      try {
        await page.screenshot({ path: file });
        return `page (os capture failed: ${String(err.message).slice(0, 120)})`;
      } catch {
        /* fall through */
      }
    }
    return `none (${String(err.message).slice(0, 160)})`;
  }
}
