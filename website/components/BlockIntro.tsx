"use client";

import { useEffect, useState } from "react";

// The opening block, ported from the app's boot screen: a grass block builds itself from its six
// faces, the name rises letter by letter, then the block folds away. Once per visit, and not at all
// when the visitor asks for less motion.
const NAME = "Nodexity";

export default function BlockIntro() {
  const [show, setShow] = useState(false);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    if (sessionStorage.getItem("nx-intro") || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      return;
    }
    sessionStorage.setItem("nx-intro", "1");
    setShow(true);
    // Timers are not cleared on cleanup: React's development double-mount must not leave it stuck.
    setTimeout(() => setLeaving(true), 1400);
    setTimeout(() => setShow(false), 1900);
  }, []);

  if (!show) return null;

  return (
    <div className={`boot${leaving ? " is-done" : ""}`} role="status" aria-label="Loading Nodexity">
      <div className="boot-stage">
        <div className="boot-cube">
          <i className="top" />
          <i className="bottom" />
          <i className="front" />
          <i className="back" />
          <i className="left" />
          <i className="right" />
        </div>
        <div className="boot-shadow" />
      </div>
      <p className="boot-name">
        {NAME.split("").map((c, i) => (
          <span key={i} style={{ "--i": i } as React.CSSProperties}>
            {c}
          </span>
        ))}
      </p>
      <button type="button" className="boot-skip" onClick={() => setLeaving(true)}>
        Skip
      </button>
    </div>
  );
}
