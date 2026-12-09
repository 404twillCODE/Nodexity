"use client";

import { usePathname } from "next/navigation";
import type { ReactNode } from "react";

// Every page comes in the same way on load and on each page change: the content rises once.
// Reduced motion shows it at once (see globals.css).
export default function PageIntro({ children }: { children: ReactNode }) {
  const pathname = usePathname();
  return (
    <div key={pathname} className="page-enter flex flex-1 flex-col">
      {children}
    </div>
  );
}
