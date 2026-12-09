"use client";

import { useEffect, useRef, type ReactNode } from "react";

// Each section comes in its own way, so the page does not repeat one motion everywhere.
export type RevealVariant = "rise" | "unfold" | "slide" | "pop";

// Reveals an element when it scrolls into view. With reduced motion it is simply shown.
export default function Reveal({
  children,
  variant = "rise",
  delay = 0,
  className = "",
}: {
  children: ReactNode;
  variant?: RevealVariant;
  delay?: number;
  className?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          el.classList.add("is-in");
          io.disconnect();
        }
      },
      { rootMargin: "0px 0px -12% 0px" },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);

  return (
    <div ref={ref} className={`reveal reveal-${variant} ${className}`} style={{ transitionDelay: `${delay}ms` }}>
      {children}
    </div>
  );
}
