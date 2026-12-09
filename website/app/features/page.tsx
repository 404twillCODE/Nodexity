import type { Metadata } from "next";
import Shot from "@/components/Shot";
import Link from "next/link";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  alternates: { canonical: "/features" },
  title: "Features",
  description: "What the Nodexity Server Manager does: servers, console, files, plugins, worlds, tunnels and more.",
};

// One screenshot of the real app per feature, a short headline and one line. Made-up servers.
const features: { src: string; headline: string; line: string }[] = [
  { src: "/shots/create-first.png", headline: "Create a server in a minute", line: "Pick the type, version and RAM. Nodexity checks your Java." },
  { src: "/shots/icon-chooser.png", headline: "Give every server its look", line: "A colour, a symbol, or your own picture." },
  { src: "/shots/running.png", headline: "Watch it all on one board", line: "Processor, memory, players and console. Move any panel." },
  { src: "/shots/console.png", headline: "Talk to your server live", line: "Type commands, see the output, search the log." },
  { src: "/shots/files.png", headline: "Edit config files safely", line: "Colours, find and replace, and a warning before a broken save." },
  { src: "/shots/plugins.png", headline: "Add plugins from Modrinth", line: "Install, switch off without deleting, and update." },
  { src: "/shots/worlds.png", headline: "Keep worlds and backups", line: "New worlds, switching, and restore with one click." },
  { src: "/shots/game-settings.png", headline: "Game settings with defaults", line: "Minecraft's own defaults, and no unusable numbers." },
  { src: "/shots/tunnels.png", headline: "Let friends join from anywhere", line: "Bring your own playit.gg, or follow guides for Cloudflare Tunnel and ngrok." },
  { src: "/shots/discord.png", headline: "Run a Discord bot", line: "Optional. Your own bot token. Not yet checked with a real token." },
  { src: "/shots/settings.png", headline: "Quiet, updated, out of the way", line: "Start with your computer, notifications, calm mode and updates." },
];

export default function FeaturesPage() {
  return (
    <div className="mx-auto w-full max-w-6xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">Features</h1>
        <p className="mt-4 text-xl text-text-secondary">Everything the Server Manager does today.</p>
      </Reveal>

      <div className="mt-16 space-y-24">
        {features.map((f, i) => (
          <Reveal key={f.headline} variant={i % 2 ? "slide" : "unfold"}>
            <div className="grid items-center gap-8 lg:grid-cols-5">
              <div className={`lg:col-span-3 ${i % 2 ? "lg:order-2" : ""}`}>
                <Shot src={f.src} caption={f.headline} />
              </div>
              <div className="lg:col-span-2">
                <h2 className="text-3xl font-extrabold leading-tight tracking-tight text-white sm:text-4xl">{f.headline}</h2>
                <p className="mt-4 text-lg leading-relaxed text-text-secondary">{f.line}</p>
              </div>
            </div>
          </Reveal>
        ))}
      </div>

      <Reveal variant="pop">
        <div className="mt-24 flex flex-col items-start gap-5 sm:flex-row sm:items-center sm:justify-between">
          <p className="text-lg text-text-secondary">Windows and Linux are tested by us. macOS 13 or newer is built and tested on GitHub&apos;s Macs.</p>
          <Link href="/download" className="btn-primary px-8 py-3 text-base" data-burst>Download</Link>
        </div>
      </Reveal>
    </div>
  );
}
