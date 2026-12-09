"use client";

import { useRef } from "react";
import Link from "next/link";
import BlockIntro from "@/components/BlockIntro";
import Reveal from "@/components/Reveal";
import Shot from "@/components/Shot";
import { assetPath } from "@/lib/asset";

// The app's block: the logo tile turns a little towards the pointer and floats above the land.
function HeroBlock() {
  const ref = useRef<HTMLDivElement>(null);

  const onMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = ref.current;
    if (!el || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const r = el.getBoundingClientRect();
    const x = (e.clientX - r.left) / r.width - 0.5;
    const y = (e.clientY - r.top) / r.height - 0.5;
    el.style.setProperty("--ry", `${(x * 26).toFixed(1)}deg`);
    el.style.setProperty("--rx", `${(-y * 22).toFixed(1)}deg`);
  };
  const onLeave = () => {
    const el = ref.current;
    if (!el) return;
    el.style.setProperty("--ry", "0deg");
    el.style.setProperty("--rx", "0deg");
  };

  return (
    <div className="block-stage" onPointerMove={onMove} onPointerLeave={onLeave}>
      <div className="block-shadow" aria-hidden />
      <div ref={ref} className="block-tilt">
        <img src={assetPath("/nodexity.svg")} alt="Nodexity logo" width={300} height={300} className="block-logo" />
      </div>
    </div>
  );
}

// One row per screenshot of the Server Manager: a picture and a line about what it gives you.
// Each row comes in its own way.
const showcase: { src: string; title: string; benefit: string; variant: "slide" | "unfold" | "rise" | "pop" }[] = [
  { src: "/shots/home.png", title: "Home", benefit: "All your servers in one place. Open one, start it, and see it come up.", variant: "slide" },
  { src: "/shots/running.png", title: "A server page", benefit: "Processor, memory, players and the console on one board. Move the panels where you like.", variant: "unfold" },
  { src: "/shots/console.png", title: "Console", benefit: "Watch the server live and type commands, with a quick list of common ones.", variant: "rise" },
  { src: "/shots/create-first.png", title: "Create a server", benefit: "Pick the type, the version and the RAM. Nodexity checks your Java first.", variant: "pop" },
  { src: "/shots/plugins.png", title: "Plugins and mods", benefit: "Install from Modrinth, switch them off without deleting, and update them.", variant: "slide" },
  { src: "/shots/worlds.png", title: "Worlds and backups", benefit: "Make new worlds, switch between them, and back up or restore one.", variant: "unfold" },
  { src: "/shots/tunnels.png", title: "Tunnels", benefit: "Guides to let friends outside your network join. You choose the service.", variant: "rise" },
];

const parts = [
  {
    name: "Server Manager",
    state: "Available now · early access",
    tone: "text-accent",
    text: "Create, run and look after Minecraft servers on your own computer.",
    href: "/features",
    cta: "See the features",
  },
  {
    name: "Launcher",
    state: "In development",
    tone: "text-[#ffc14d]",
    text: "Play Minecraft with mods and modpacks from Modrinth. Instances, one-click Play, mod loaders.",
    href: "/launcher",
    cta: "What is planned",
  },
  {
    name: "ARK server manager",
    state: "In development",
    tone: "text-[#ffb347]",
    text: "A server manager for ARK: Survival, under a jungle and a volcano.",
    href: "/ark",
    cta: "What is planned",
  },
];

const systems = [
  { name: "Windows", state: "Tested by us", text: "Windows 10 and 11. Needs WebView2, which they normally already have." },
  { name: "Linux", state: "Tested by us", text: "An AppImage. Tested by us, including in WSL." },
  { name: "macOS 13 or newer", state: "Not yet checked by hand", text: "Built and click-tested on GitHub's Macs. Not yet checked on a real Mac." },
];

export default function Home() {
  return (
    <div className="flex flex-1 flex-col">
      <BlockIntro />

      {/* 1. Hero: the block builds, the world moves with the pointer, the name rises. */}
      <section className="flex min-h-[calc(100svh-96px)] flex-col items-center justify-center px-6 pb-10 pt-6 text-center">
        <HeroBlock />
        <h1 className="rise mt-6 text-[64px] font-extrabold leading-none tracking-[-0.05em] text-white sm:text-[96px] lg:text-[120px]" style={{ animationDelay: "0.15s" }}>
          Nodexity
        </h1>
        <p className="rise mt-3 text-lg font-semibold text-accent sm:text-xl" style={{ animationDelay: "0.25s" }}>
          Minecraft tools that run on your own computer.
        </p>
        <div className="rise mt-8 flex flex-wrap items-center justify-center gap-3" style={{ animationDelay: "0.35s" }}>
          <Link href="/download" className="btn-primary px-8 py-3 text-base" data-burst>
            Download the Server Manager
          </Link>
          <a href="#showcase" className="btn-secondary px-8 py-3 text-base">
            See it
          </a>
        </div>
        <p className="rise mt-5 max-w-md text-xs leading-relaxed text-text-muted" style={{ animationDelay: "0.45s" }}>
          Nodexity is in early development and is not fully released yet.
        </p>
      </section>

      {/* 2. What it is: one short paragraph, rising in. */}
      <section className="mx-auto w-full max-w-3xl px-6 pb-20 text-center">
        <Reveal variant="rise">
          <p className="text-2xl font-semibold leading-snug tracking-tight text-white sm:text-3xl">
            Nodexity is a Minecraft toolkit. It runs your servers on your own computer, keeps your worlds there too, and shows you what is happening in plain words.
          </p>
        </Reveal>
      </section>

      {/* 3. The Server Manager, with real screenshots. Each row comes in its own way. */}
      <section id="showcase" className="mx-auto w-full max-w-5xl scroll-mt-24 px-6 pb-24">
        <Reveal variant="pop">
          <p className="text-sm font-semibold text-accent">The Server Manager</p>
          <h2 className="mt-2 text-3xl font-extrabold tracking-tight text-white sm:text-4xl">Seven things you will use.</h2>
        </Reveal>
        <div className="mt-12 space-y-16">
          {showcase.map((s, i) => (
            <div key={s.src} className={`grid items-center gap-8 md:grid-cols-2 ${i % 2 ? "md:[&>*:first-child]:order-2" : ""}`}>
              <Reveal variant={s.variant} delay={60}>
                <Shot src={s.src} caption={s.title} />
              </Reveal>
              <Reveal variant="rise" delay={180}>
                <h3 className="text-2xl font-extrabold tracking-tight text-white">{s.title}</h3>
                <p className="mt-3 text-base leading-relaxed text-text-secondary">{s.benefit}</p>
              </Reveal>
            </div>
          ))}
        </div>
        <p className="mt-16 text-center">
          <Link href="/features" className="text-sm font-semibold text-accent hover:underline">
            All the features →
          </Link>
        </p>
      </section>

      {/* 4. Free, local, nothing uploaded: three plain statements that slide in one after another. */}
      <section className="mx-auto w-full max-w-5xl px-6 pb-24">
        <div className="grid gap-3 sm:grid-cols-3">
          {[
            ["Free", "Download it and use it. Nothing to buy to get started."],
            ["Local", "Servers, worlds and settings stay on your computer."],
            ["Nothing uploaded", "Your data is never sent anywhere. The app only goes online to fetch server files, plugins and updates."],
          ].map(([head, body], i) => (
            <Reveal key={head} variant="slide" delay={i * 120} className="h-full">
              <div className="system-card h-full p-6">
                <h3 className="text-xl font-extrabold text-white">{head}</h3>
                <p className="mt-2 text-sm leading-relaxed text-text-secondary">{body}</p>
              </div>
            </Reveal>
          ))}
        </div>
      </section>

      {/* 5. The other two parts, clearly labelled as in development. */}
      <section className="mx-auto w-full max-w-5xl px-6 pb-24">
        <Reveal variant="rise">
          <p className="text-sm font-semibold text-accent">One app, three parts</p>
          <h2 className="mt-2 text-3xl font-extrabold tracking-tight text-white sm:text-4xl">Install them together, or one at a time.</h2>
        </Reveal>
        <div className="mt-8 grid gap-3 md:grid-cols-3">
          {parts.map((p, i) => (
            <Reveal key={p.name} variant="unfold" delay={i * 110} className="h-full">
              <article data-tilt="4" className="system-card flex h-full flex-col p-6">
                <span className={`text-xs font-semibold ${p.tone}`}>{p.state}</span>
                <h3 className="mt-2 text-2xl font-extrabold tracking-tight text-white">{p.name}</h3>
                <p className="mt-2 flex-1 text-sm leading-relaxed text-text-secondary">{p.text}</p>
                <Link href={p.href} className="mt-5 text-sm font-semibold text-accent hover:underline">{p.cta} →</Link>
              </article>
            </Reveal>
          ))}
        </div>
      </section>

      {/* 6. Supported systems: a row that fades in. */}
      <section className="mx-auto w-full max-w-5xl px-6 pb-24">
        <Reveal variant="pop">
          <h2 className="text-2xl font-extrabold tracking-tight text-white">Systems</h2>
        </Reveal>
        <div className="mt-6 grid gap-3 md:grid-cols-3">
          {systems.map((s, i) => (
            <Reveal key={s.name} variant="rise" delay={i * 90} className="h-full">
              <div className="system-card h-full p-5">
                <p className="text-xs font-semibold text-accent">{s.state}</p>
                <h3 className="mt-1 font-semibold text-white">{s.name}</h3>
                <p className="mt-1.5 text-sm leading-relaxed text-text-secondary">{s.text}</p>
              </div>
            </Reveal>
          ))}
        </div>
      </section>

      {/* 7. Latest version and patch notes. */}
      <section className="mx-auto w-full max-w-5xl px-6 pb-24">
        <Reveal variant="slide">
          <div className="system-card flex flex-col gap-4 p-7 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <p className="text-xs font-semibold text-accent">Latest version: 0.6.0</p>
              <h2 className="mt-1 text-2xl font-extrabold tracking-tight text-white">What changed</h2>
              <ul className="mt-3 list-disc space-y-1 pl-5 text-sm text-text-secondary">
                <li>A file editor with colours, find and replace, and a warning before a broken save.</li>
                <li>Game settings show Minecraft&apos;s defaults and refuse unusable numbers.</li>
                <li>Plugins show their version, and the Advanced tab shows disk use.</li>
              </ul>
            </div>
            <Link href="/patch-notes" className="btn-secondary shrink-0 px-6 py-2.5">
              All patch notes
            </Link>
          </div>
        </Reveal>
      </section>

      {/* 8. Final call to action. */}
      <section className="mx-auto w-full max-w-3xl px-6 pb-28 text-center">
        <Reveal variant="unfold">
          <h2 className="text-4xl font-extrabold tracking-tight text-white sm:text-5xl">Run your first server today.</h2>
          <p className="mt-4 text-text-secondary">Free to download. Windows, Linux, and macOS 13 or newer.</p>
          <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
            <Link href="/download" className="btn-primary px-8 py-3 text-base" data-burst>
              Download the Server Manager
            </Link>
            <Link href="/features" className="btn-secondary px-8 py-3 text-base">
              See the features
            </Link>
          </div>
        </Reveal>
      </section>
    </div>
  );
}
