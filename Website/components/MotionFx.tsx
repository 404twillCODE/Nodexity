"use client";

import { useEffect } from "react";
import { usePathname } from "next/navigation";

// Movement that follows the pointer, ported from the app's fx.rs:
// the world leans with the pointer, panels and cards tilt, and a Start-style button bursts into
// blocks. Nothing runs while the pointer is still, while the window is in the background, or when
// the visitor asks for less motion.
const COLORS = ["#5ee08a", "#2f9e55", "#8a5a34", "#c8cfd8", "#ffd23c"];

// Every page gets the same motion: sections and cards come in one after another, each in its own
// way, and cards lean with the pointer. Runs again on each page change. Nothing for reduced motion.
const VARIANTS = ["rise", "slide", "unfold", "pop"] as const;

function enhancePage(root: HTMLElement): IntersectionObserver | null {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return null;
  root.querySelectorAll<HTMLElement>(".system-card:not([data-tilt])").forEach((el) => (el.dataset.tilt = "3"));
  const targets = Array.from(root.querySelectorAll<HTMLElement>("main section, main article")).filter(
    (el) => !el.classList.contains("reveal") && !el.closest(".reveal") && !el.querySelector(".reveal") && el.children.length > 0,
  );
  if (!targets.length) return null;
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (e.isIntersecting) {
          (e.target as HTMLElement).classList.add("is-in");
          io.unobserve(e.target);
        }
      }
    },
    { rootMargin: "0px 0px -10% 0px" },
  );
  targets.forEach((el, i) => {
    el.classList.add("reveal", `reveal-${VARIANTS[i % VARIANTS.length]}`);
    el.style.transitionDelay = `${(i % 3) * 70}ms`;
    io.observe(el);
  });
  return io;
}

export default function MotionFx() {
  const pathname = usePathname();

  useEffect(() => {
    let io: IntersectionObserver | null = null;
    const t = window.setTimeout(() => {
      io = enhancePage((document.querySelector("main") as HTMLElement | null) ?? document.body);
    }, 60);
    return () => {
      window.clearTimeout(t);
      io?.disconnect();
    };
  }, [pathname]);

  useEffect(() => {
    const root = document.documentElement;
    const still = () =>
      window.matchMedia("(prefers-reduced-motion: reduce)").matches ||
      root.classList.contains("reduce-motion");

    let queued = false;
    let last: PointerEvent | null = null;
    let leaning: HTMLElement | null = null;
    const rest = (el: HTMLElement) => {
      el.style.removeProperty("--rx");
      el.style.removeProperty("--ry");
    };

    const onMove = (e: PointerEvent) => {
      last = e;
      if (queued) return;
      queued = true;
      requestAnimationFrame(() => {
        queued = false;
        if (!last || still() || root.classList.contains("is-away")) return;
        const scene = document.querySelector<HTMLElement>(".scene");
        if (scene) {
          scene.style.setProperty("--mx", (last.clientX / innerWidth - 0.5).toFixed(3));
          scene.style.setProperty("--my", (last.clientY / innerHeight - 0.5).toFixed(3));
        }
        // A held button means a drag: do not tilt away from the pointer.
        const target = last.target as HTMLElement | null;
        const el = last.buttons ? null : (target?.closest?.("[data-tilt]") as HTMLElement | null);
        if (leaning && leaning !== el) rest(leaning);
        leaning = el;
        if (el) {
          const r = el.getBoundingClientRect();
          const max = Number(el.dataset.tilt) || 6;
          el.style.setProperty("--ry", `${(((last.clientX - r.left) / r.width - 0.5) * max * 2).toFixed(2)}deg`);
          el.style.setProperty("--rx", `${((0.5 - (last.clientY - r.top) / r.height) * max * 2).toFixed(2)}deg`);
        }
      });
    };

    const onDown = (e: PointerEvent) => {
      const btn = (e.target as HTMLElement | null)?.closest?.("[data-burst]") as HTMLElement | null;
      if (!btn || still()) return;
      for (let i = 0; i < 22; i++) {
        const bit = document.createElement("span");
        bit.className = "burst";
        const angle = (Math.PI * 2 * i) / 22;
        const far = 60 + Math.random() * 120;
        bit.style.cssText = `left:${e.clientX}px;top:${e.clientY}px;--x:${Math.cos(angle) * far}px;--y:${Math.sin(angle) * far - 40}px;--c:${COLORS[i % COLORS.length]};--s:${6 + Math.random() * 8}px`;
        bit.addEventListener("animationend", () => bit.remove());
        document.body.append(bit);
      }
    };

    const onBlur = () => root.classList.add("is-away");
    const onFocus = () => root.classList.remove("is-away");

    window.addEventListener("pointermove", onMove, { passive: true });
    window.addEventListener("pointerdown", onDown, true);
    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerdown", onDown, true);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
    };
  }, []);

  return null;
}
