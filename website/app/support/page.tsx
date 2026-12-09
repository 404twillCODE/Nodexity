import type { Metadata } from "next";
import Link from "next/link";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  alternates: { canonical: "/support" },
  title: "Support",
  description: "Get help with the Nodexity Server Manager: the FAQ, GitHub issues and Discord.",
};

export default function SupportPage() {
  return (
    <div className="mx-auto w-full max-w-4xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">Support</h1>
        <p className="mt-4 text-xl text-text-secondary">Start with the FAQ. If that does not help, tell us.</p>
      </Reveal>
      <div className="mt-12 grid gap-4 sm:grid-cols-3">
        <Reveal variant="slide"><Link href="/faq" className="system-card block h-full p-6"><h2 className="font-extrabold text-white">FAQ</h2><p className="mt-2 text-sm text-text-secondary">Short answers to common questions.</p></Link></Reveal>
        <Reveal variant="unfold" delay={100}><a href="https://github.com/404twillCODE/Nodexity/issues/new/choose" className="system-card block h-full p-6"><h2 className="font-extrabold text-white">Report a problem</h2><p className="mt-2 text-sm text-text-secondary">On GitHub. Say your system and the version.</p></a></Reveal>
        <Reveal variant="rise" delay={200}><a href="https://discord.gg/rFJeUQ6CbE" className="system-card block h-full p-6"><h2 className="font-extrabold text-white">Discord</h2><p className="mt-2 text-sm text-text-secondary">Questions and feedback.</p></a></Reveal>
      </div>
    </div>
  );
}
