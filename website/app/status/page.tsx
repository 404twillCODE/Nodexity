import type { Metadata } from "next";
import Link from "next/link";

export const metadata: Metadata = {
  alternates: { canonical: "/status" },
  title: "Status",
  description:
    "Nodexity service status — current state of the website, desktop app, and planned services.",
};

export default function StatusPage() {
  return (
    <section className="full-width-section relative">
      <div className="section-content mx-auto w-full max-w-4xl px-4 py-24 sm:px-6 lg:px-8 lg:py-32">
        <div className="mb-10">
          <h1 className="font-mono text-3xl font-semibold tracking-tight text-text-primary sm:text-4xl lg:text-5xl">
            STATUS
          </h1>
          <p className="mt-4 text-base leading-relaxed text-text-secondary sm:text-lg">
            All systems operational. No incidents reported.
          </p>
        </div>
        <div className="space-y-4 border-t border-border pt-8 text-sm text-text-secondary sm:text-base">
          <div>
            <span className="text-text-primary">Website:</span> Online
          </div>
          <div>
            <span className="text-text-primary">Server Manager:</span> Early access, version 0.6.0
          </div>
          <div>
            <span className="text-text-primary">Launcher:</span> In development
          </div>
          <div>
            <span className="text-text-primary">ARK server manager:</span> In development
          </div>
          <div>
            <span className="text-text-primary">Community:</span> Online
          </div>
        </div>
        <p className="mt-6 text-xs text-text-muted">
          Last updated by hand, with each release.
        </p>
        <div className="mt-10 flex flex-wrap gap-4">
          <a
            href="https://discord.gg/rFJeUQ6CbE"
            target="_blank"
            rel="noopener noreferrer"
            className="btn-discord"
          >
            <span className="relative z-20 font-mono">JOIN DISCORD</span>
          </a>
          <Link href="/" className="btn-secondary">
            <span className="relative z-20 font-mono">BACK HOME</span>
          </Link>
        </div>
      </div>
    </section>
  );
}
