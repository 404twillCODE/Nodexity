import type { Metadata } from "next";
import Shot from "@/components/Shot";
import Reveal from "@/components/Reveal";
import Link from "next/link";

export const metadata: Metadata = {
  alternates: { canonical: "/download" },
  title: "Download",
  description: "Download the Nodexity Server Manager for Windows, macOS and Linux.",
};

// The release file names are fixed by the release workflow. "latest/download" always serves the
// newest release. Do not rename them.
const RELEASES = "https://github.com/404twillCODE/Nodexity/releases/latest";
const DOWNLOADS = [
  { label: "Windows", file: "Nodexity.exe" },
  { label: "macOS (Apple silicon)", file: "Nodexity-mac-arm64.dmg" },
  { label: "macOS (Intel)", file: "Nodexity-mac-x64.dmg" },
  { label: "Linux", file: "Nodexity-linux-x86_64.AppImage" },
].map((d) => ({ ...d, url: `${RELEASES}/download/${d.file}` }));

export default function DownloadPage() {
  return (
    <div className="mx-auto w-full max-w-6xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <p className="text-sm font-semibold text-accent">Early access · free</p>
        <h1 className="mt-3 text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">Download</h1>
        <p className="mt-4 max-w-2xl text-xl text-text-secondary">The Server Manager, for your computer.</p>
      </Reveal>

      <Reveal variant="pop">
        <div className="mt-10 flex flex-wrap gap-3">
          {DOWNLOADS.map((d) => (
            <a key={d.file} href={d.url} className="btn-primary px-7 py-3 text-base" data-burst>
              {d.label}
            </a>
          ))}
        </div>
        <p className="mt-4 text-sm text-text-muted">
          Need another file or an older version?{" "}
          <a href={RELEASES} className="text-accent hover:underline">All releases on GitHub</a>.
        </p>
      </Reveal>

      <div className="mt-20 grid gap-6 md:grid-cols-3">
        <Reveal variant="slide"><Shot src="/shots/home.png" caption="Home" /></Reveal>
        <Reveal variant="unfold" delay={120}><Shot src="/shots/running.png" caption="A running server" /></Reveal>
        <Reveal variant="rise" delay={240}><Shot src="/shots/create-first.png" caption="Create a server" /></Reveal>
      </div>

      <div className="mt-20 grid gap-6 md:grid-cols-2">
        <Reveal variant="rise">
          <div className="system-card h-full p-7">
            <h2 className="text-xl font-extrabold text-white">Before you start</h2>
            <ul className="mt-4 list-disc space-y-2 pl-5 text-sm leading-relaxed text-text-secondary">
              <li>Minecraft servers need Java. Nodexity finds the Java you have.</li>
              <li>Windows 10 and 11 need WebView2, which they normally already have.</li>
              <li>macOS 13 or newer. The app is not signed by Apple, so macOS may block it the first time.</li>
              <li>Linux: make the AppImage executable before you run it.</li>
            </ul>
          </div>
        </Reveal>
        <Reveal variant="unfold" delay={120}>
          <div className="system-card h-full p-7">
            <h2 className="text-xl font-extrabold text-white">What is tested</h2>
            <ul className="mt-4 list-disc space-y-2 pl-5 text-sm leading-relaxed text-text-secondary">
              <li>Windows and Linux: tested by us.</li>
              <li>macOS: built and click-tested on GitHub&apos;s Macs. Not yet checked by hand on a real Mac.</li>
              <li>Something not working? <a href="https://github.com/404twillCODE/Nodexity/issues/new/choose" className="text-accent hover:underline">Open an issue</a>.</li>
            </ul>
          </div>
        </Reveal>
      </div>

      <Reveal variant="pop">
        <p className="mt-16 text-sm text-text-muted">
          Read what changed in each release in the <Link href="/patch-notes" className="text-accent hover:underline">patch notes</Link>.
        </p>
      </Reveal>
    </div>
  );
}
