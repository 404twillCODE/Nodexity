"use client";

import { useState } from "react";
import Link from "next/link";
import { assetPath } from "@/lib/asset";

const DISCORD_URL = "https://discord.gg/rFJeUQ6CbE";

// Top bar: the logo, then a row of round pills, as in the app's rail.
const links = [
  { href: "/download", label: "Download" },
  { href: "/features", label: "Features" },
  { href: "/patch-notes", label: "Patch notes" },
  { href: "/status", label: "Status" },
  { href: "/faq", label: "FAQ" },
];

export function SystemTopBar() {
  const [open, setOpen] = useState(false);

  return (
    <header className="relative z-20 flex w-full shrink-0 justify-center px-4 pt-4 sm:px-6">
      <div className="flex w-full max-w-5xl items-center gap-3 rounded-pill border border-white/10 bg-[#0b0d11b3] py-2 pl-3 pr-2 shadow-[0_10px_30px_#0006] backdrop-blur-xl">
        <Link href="/" className="flex shrink-0 items-center gap-2.5 pr-2 text-[15px] font-bold tracking-tight">
          <img src={assetPath("/nodexity.svg")} alt="" width={30} height={30} className="h-[30px] w-[30px]" aria-hidden />
          Nodexity
        </Link>

        <nav aria-label="Main" className="ml-auto hidden items-center gap-1 sm:flex">
          {links.map(({ href, label }) => (
            <Link
              key={href}
              href={href}
              className="rounded-pill px-3.5 py-1.5 text-[13px] font-medium text-text-secondary transition-colors hover:bg-white/10 hover:text-white"
            >
              {label}
            </Link>
          ))}
          <a
            href={DISCORD_URL}
            target="_blank"
            rel="noopener noreferrer"
            className="rounded-pill px-3.5 py-1.5 text-[13px] font-medium text-text-secondary transition-colors hover:bg-white/10 hover:text-white"
          >
            Discord
          </a>
        </nav>

        <div className="relative ml-auto sm:hidden">
          <button
            type="button"
            onClick={() => setOpen((o) => !o)}
            className="rounded-pill border border-white/15 px-4 py-1.5 text-[13px] font-medium text-text-primary"
            aria-expanded={open}
            aria-controls="mobile-menu"
          >
            Menu
          </button>
          {open && (
            <div
              id="mobile-menu"
              className="absolute right-0 top-full z-40 mt-2 w-48 rounded-2xl border border-white/10 bg-[#12151ae8] p-1.5 shadow-[0_20px_40px_#000b] backdrop-blur-xl"
            >
              {links.map(({ href, label }) => (
                <Link
                  key={href}
                  href={href}
                  onClick={() => setOpen(false)}
                  className="block rounded-xl px-3.5 py-2.5 text-sm text-text-secondary hover:bg-white/10 hover:text-white"
                >
                  {label}
                </Link>
              ))}
              <a
                href={DISCORD_URL}
                target="_blank"
                rel="noopener noreferrer"
                className="block rounded-xl px-3.5 py-2.5 text-sm text-text-secondary hover:bg-white/10 hover:text-white"
              >
                Discord
              </a>
            </div>
          )}
        </div>
      </div>
    </header>
  );
}

export function SystemFooter() {
  const currentYear = new Date().getFullYear();

  return (
    <footer className="relative z-10 mt-auto px-6 pb-8 pt-16">
      <div className="mx-auto flex max-w-5xl flex-col items-center justify-between gap-4 border-t border-white/10 pt-6 sm:flex-row">
        <p className="text-xs text-text-muted">© {currentYear} Nodexity</p>
        <nav aria-label="Footer" className="flex flex-wrap justify-center gap-x-6 gap-y-2">
          {[
            ["/privacy", "Privacy"],
            ["/terms", "Terms"],
            ["/docs", "Docs"],
            ["/compare", "Compare"],
            ["/support", "Support"],
            ["/donate", "Donate"],
            ["/settings", "Settings"],
          ].map(([href, label]) => (
            <Link key={href} href={href} className="text-xs text-text-muted transition-colors hover:text-white">
              {label}
            </Link>
          ))}
        </nav>
      </div>
    </footer>
  );
}
