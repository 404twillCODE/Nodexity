"use client";

import { useEffect, useState } from "react";

// The launcher's own animation: an instance gets its files, its loader and its mods, then Play
// lights up. It loops slowly. With reduced motion it shows the finished state and does not loop.
const STEPS = [
  { label: "Checking files", pct: 22 },
  { label: "Installing Fabric loader", pct: 58 },
  { label: "Adding 6 mods from Modrinth", pct: 84 },
  { label: "Ready to play", pct: 100 },
];

export default function LauncherDemo() {
  const [step, setStep] = useState(STEPS.length - 1);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let i = 0;
    setStep(0);
    const id = window.setInterval(() => {
      i = (i + 1) % (STEPS.length + 2);
      setStep(Math.min(i, STEPS.length - 1));
    }, 1300);
    return () => window.clearInterval(id);
  }, []);

  const current = STEPS[step];
  const ready = step === STEPS.length - 1;

  return (
    <div className="system-card mx-auto w-full max-w-2xl p-6" data-tilt="2" aria-label="Launcher preview, made up">
      <div className="flex items-center gap-4">
        <div className="block-mini" aria-hidden>
          <i className="top" />
          <i className="front" />
          <i className="right" />
        </div>
        <div className="min-w-0 flex-1 text-left">
          <p className="text-sm text-text-muted">Instance</p>
          <p className="truncate text-lg font-bold text-white">Adventure pack · 1.21.1</p>
        </div>
        <button type="button" className={`btn-primary cursor-pointer px-7 py-2.5 disabled:cursor-not-allowed ${ready ? "launch-ready" : "opacity-60"}`} data-burst disabled={!ready}>
          Play
        </button>
      </div>
      <div className="mt-6 h-2 overflow-hidden rounded-full bg-white/10">
        <div className="launch-bar h-full rounded-full bg-accent transition-[width] duration-700 ease-out" style={{ width: `${current.pct}%` }} />
      </div>
      <p className="mt-3 text-left text-sm text-text-secondary" aria-live="polite">{current.label}</p>
    </div>
  );
}
