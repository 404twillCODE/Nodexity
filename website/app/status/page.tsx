import type { Metadata } from "next";
import Link from "next/link";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  alternates: { canonical: "/status" },
  title: "Status",
  description: "Where each part of Nodexity stands today: the website, the Server Manager, the launcher and ARK.",
};

const parts = [
  ["Website", "Online"],
  ["Server Manager", "Early access, version 0.6.0"],
  ["Launcher", "In development"],
  ["ARK server manager", "In development"],
];

export default function StatusPage() {
  return (
    <div className="mx-auto w-full max-w-3xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-6xl">Status</h1>
        <p className="mt-4 text-xl leading-relaxed text-text-secondary">Where each part of Nodexity stands today.</p>
      </Reveal>
      <div className="mt-12 space-y-4">
        {parts.map(([name, state], i) => (
          <Reveal key={name} variant={i % 2 ? "slide" : "rise"}>
            <div className="system-card flex items-center justify-between gap-4 p-6">
              <h2 className="font-bold text-white">{name}</h2>
              <p className="text-right text-sm text-text-secondary">{state}</p>
            </div>
          </Reveal>
        ))}
      </div>
      <Reveal variant="pop">
        <p className="mt-8 text-sm text-text-muted">Updated by hand with each release. Problems and news are posted on GitHub and Discord.</p>
        <div className="mt-8 flex flex-wrap gap-4">
          <a href="https://discord.gg/rFJeUQ6CbE" target="_blank" rel="noopener noreferrer" className="btn-discord">
            <span className="relative z-20">Join Discord</span>
          </a>
          <Link href="/" className="btn-secondary">
            <span className="relative z-20">Back home</span>
          </Link>
        </div>
      </Reveal>
    </div>
  );
}
