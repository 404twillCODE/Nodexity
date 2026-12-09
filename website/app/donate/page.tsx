import type { Metadata } from "next";
import Link from "next/link";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  alternates: { canonical: "/donate" },
  title: "Support the project",
  description: "How to support Nodexity: star it, report bugs, share feedback. Donations are not open yet.",
};

const ways = [
  { title: "Star it on GitHub", text: "It helps others find Nodexity.", href: "https://github.com/404twillCODE/Nodexity", cta: "Open on GitHub" },
  { title: "Report a bug", text: "Tell us your system and version. Every report helps.", href: "https://github.com/404twillCODE/Nodexity/issues/new/choose", cta: "Open an issue" },
  { title: "Talk to us", text: "Ideas, questions and feedback, on Discord.", href: "https://discord.gg/rFJeUQ6CbE", cta: "Join Discord" },
];

export default function DonatePage() {
  return (
    <div className="mx-auto w-full max-w-5xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">Support the project</h1>
        <p className="mt-4 max-w-2xl text-xl text-text-secondary">Nodexity is in early development. The best help right now is a report or a star.</p>
      </Reveal>
      <div className="mt-14 grid gap-4 md:grid-cols-3">
        {ways.map((w, i) => (
          <Reveal key={w.title} variant="rise" delay={i * 100} className="h-full">
            <article data-tilt="4" className="system-card flex h-full flex-col p-6">
              <h2 className="text-xl font-extrabold text-white">{w.title}</h2>
              <p className="mt-2 flex-1 text-sm leading-relaxed text-text-secondary">{w.text}</p>
              <a href={w.href} target="_blank" rel="noopener noreferrer" className="mt-5 text-sm font-semibold text-accent hover:underline">{w.cta} →</a>
            </article>
          </Reveal>
        ))}
      </div>
      <Reveal variant="pop">
        <p className="mt-14 text-sm text-text-muted">
          Donations are not open yet. When they are, they will be listed here. <Link href="/" className="text-accent hover:underline">Back to home</Link>.
        </p>
      </Reveal>
    </div>
  );
}
