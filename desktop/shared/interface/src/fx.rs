//! Movement that follows the pointer: depth in the world, cards that lean, and blocks that burst
//! from a Start button. Nothing here runs while the pointer is still.
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = r#"
export function install_motion() {
  const root = document.documentElement;
  const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches || !!document.querySelector('.reduce-motion');
  let queued = false, last = null, leaning = null;
  const rest = (el) => { el.style.removeProperty('--rx'); el.style.removeProperty('--ry'); };
  addEventListener('pointermove', (e) => {
    last = e;
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      if (still()) return;
      const scene = document.querySelector('.scene');
      if (scene) {
        scene.style.setProperty('--mx', (last.clientX / innerWidth - .5).toFixed(3));
        scene.style.setProperty('--my', (last.clientY / innerHeight - .5).toFixed(3));
      }
      // A button held down means a drag, which must not be tilted away from the pointer.
      const el = last.buttons ? null : last.target.closest?.('[data-tilt]');
      if (leaning && leaning !== el) rest(leaning);
      leaning = el;
      if (el) {
        const r = el.getBoundingClientRect(), max = Number(el.dataset.tilt) || 6;
        el.style.setProperty('--ry', (((last.clientX - r.left) / r.width - .5) * max * 2).toFixed(2) + 'deg');
        el.style.setProperty('--rx', ((.5 - (last.clientY - r.top) / r.height) * max * 2).toFixed(2) + 'deg');
      }
    });
  }, { passive: true });
  addEventListener('pointerdown', (e) => {
    const go = e.target.closest?.('.pill.is-go');
    if (!go || go.disabled || still() || !/start/i.test(go.textContent)) return;
    const colors = ['#5ee08a', '#2f9e55', '#8a5a34', '#c8cfd8', '#ffd23c'];
    for (let i = 0; i < 22; i++) {
      const bit = document.createElement('span');
      bit.className = 'burst';
      const angle = Math.PI * 2 * i / 22, far = 60 + Math.random() * 120;
      bit.style.cssText = `left:${e.clientX}px;top:${e.clientY}px;--x:${Math.cos(angle) * far}px;--y:${Math.sin(angle) * far - 40}px;--c:${colors[i % colors.length]};--s:${6 + Math.random() * 8}px`;
      bit.addEventListener('animationend', () => bit.remove());
      document.body.append(bit);
    }
  }, true);
  // Nothing drifts while the window is in the background.
  addEventListener('blur', () => root.classList.add('is-away'));
  addEventListener('focus', () => root.classList.remove('is-away'));
}
"#)]
extern "C" {
    pub fn install_motion();
}
