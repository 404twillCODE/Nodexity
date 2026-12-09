import type { Metadata } from "next";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  alternates: { canonical: "/privacy" },
  title: "Privacy",
  description: "Nodexity is local first. Your servers, worlds and settings stay on your computer.",
};

export default function PrivacyPage() {
  return (
    <div className="mx-auto w-full max-w-3xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-6xl">Privacy</h1>
        <p className="mt-4 text-xl leading-relaxed text-text-secondary">Your servers, worlds and settings stay on your computer.</p>
      </Reveal>
      <div className="mt-12 space-y-4">
        {[
          ["Data collection", "The Server Manager does not collect data by default. It has no account and no telemetry."],
          ["Where data lives", "On your computer. The app goes online only for things you ask for, such as downloading server files or plugins."],
          ["This website", "No third-party trackers."],
          ["Questions", "Ask on GitHub or Discord."],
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
        <p className="mt-10 text-sm text-text-muted">A short summary while Nodexity is in early access. It will be expanded before a full release.</p>
      </Reveal>
    </div>
  );
}
