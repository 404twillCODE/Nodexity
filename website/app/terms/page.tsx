import type { Metadata } from "next";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  alternates: { canonical: "/terms" },
  title: "Terms",
  description: "Terms for using the Nodexity early-access software and website.",
};

export default function TermsPage() {
  return (
    <div className="mx-auto w-full max-w-3xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-6xl">Terms</h1>
        <p className="mt-4 text-xl leading-relaxed text-text-secondary">The short version while Nodexity is in early access.</p>
      </Reveal>
      <div className="mt-12 space-y-4">
        {[
          ["Early access", "Features may change or break without notice."],
          ["Back up", "Keep copies of your worlds and configuration files."],
          ["As it is", "The software is provided without warranty."],
          ["Licences", "The app is AGPL-3.0. This website is MIT. See the repository."],
        ].map(([h, t], i) => (
          <Reveal key={h} variant={i % 2 ? "slide" : "rise"}>
            <div className="system-card p-6">
              <h2 className="font-bold text-white">{h}</h2>
              <p className="mt-1.5 text-text-secondary">{t}</p>
            </div>
          </Reveal>
        ))}
      </div>
      <Reveal variant="pop">
        <p className="mt-10 text-sm text-text-muted">The full terms will be published before a full release.</p>
      </Reveal>
    </div>
  );
}
