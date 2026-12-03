"use client";

import { motion, useInView } from "framer-motion";
import { useRef, useState } from "react";
import Link from "next/link";
import DonateBeforeDownloadModal, {
  DOWNLOADS,
  GITHUB_RELEASES_URL,
} from "@/components/DonateBeforeDownloadModal";

const features = [
  {
    title: "Multiple Server Types",
    description:
      "Support for all major Minecraft server implementations including Paper, Spigot, Vanilla, Fabric, Forge, Purpur, Velocity, Waterfall, BungeeCord, and custom JAR files. Each server type is automatically configured with appropriate settings and version management.",
    details: [
      "Paper - High performance Spigot fork with optimizations",
      "Spigot - Popular Bukkit fork with plugin support",
      "Vanilla - Official Minecraft server",
      "Fabric - Lightweight mod loader",
      "Forge - Full featured modding platform",
      "Purpur - Paper fork with additional features",
      "Velocity - Modern proxy server",
      "Waterfall - BungeeCord fork",
      "BungeeCord - Network proxy server",
      "Custom JAR - Support for any server implementation",
    ],
  },
  {
    title: "Server Lifecycle Management",
    description:
      "Start, stop, restart and force stop your servers. See CPU and RAM use for each running server, total disk use across servers, and set how much RAM each server gets.",
    details: [
      "Start and stop servers with one click",
      "Restart with a clean shutdown",
      "Force stop for a server that stops responding",
      "CPU use per server",
      "RAM use per server (MB and GB)",
      "Total disk use across servers",
      "RAM allocation per server, with memory detection",
      "Totals across all servers",
      "Version choice that points out which versions need a newer Java",
    ],
  },
  {
    title: "Integrated Server Console",
    description:
      "Live server output and commands inside the app, with search, filters and command history. Clearing the view does not delete the server's log files.",
    details: [
      "Live console output",
      "Command input with history and Tab completion",
      "Jump to the latest output",
      "Search the console",
      "Filter by level or commands",
      "Timestamps",
      "Copy the output to the clipboard",
      "Clear the view",
    ],
  },
  {
    title: "World Manager",
    description:
      "Create, switch, rename and delete worlds, and back them up and restore them. The Overworld, Nether and End are handled together. Changes are made while the server is stopped.",
    details: [
      "View a server's worlds",
      "Create a new world, with an optional seed",
      "Rename and delete worlds",
      "Switch the active world",
      "Back up a world",
      "Restore a backup",
      "Edit a world's files, including NBT data",
    ],
  },
  {
    title: "Plugin Manager",
    description:
      "Install plugins from Modrinth, turn them off and on, check for updates and update them. Fabric and Forge servers get the same for mods.",
    details: [
      "Search and install from Modrinth",
      "Enable and disable without deleting",
      "Check for updates and update (full releases only)",
      "Open a plugin's configuration files",
      "Version and description of what is installed",
      "Mods for Fabric and Forge servers",
    ],
  },
  {
    title: "File Editor",
    description:
      "Edit server files inside the app: configuration files as text, and world data (NBT) as a tree or hex.",
    details: [
      "Browse the server folder",
      "Edit and save text files",
      "Colouring, find and replace",
      "A warning before saving a broken file",
      "Edit NBT data files",
      "Hex view for other binary files",
    ],
  },
  {
    title: "Resource Monitoring",
    description:
      "CPU, RAM, disk and player figures across your servers, with graphs while the app is open.",
    details: [
      "CPU use per server",
      "RAM use per server (MB and GB)",
      "Disk use per server and in total",
      "Totals across all servers",
      "Graphs of up to the last hour",
    ],
  },
  {
    title: "Server Properties Editor",
    description: "A form for server.properties, so you do not have to edit the text by hand.",
    details: [
      "Grouped settings with search",
      "Help text and defaults for common settings",
      "Unusable numbers and ports are refused",
      "Save changes; they apply after a restart",
    ],
  },
  {
    title: "Local-First Architecture",
    description:
      "Your servers, settings and worlds are stored on your computer. Nodexity goes online to download server files, plugins and updates; there is no account and no telemetry.",
    details: [
      "Data stored on your computer",
      "No cloud sync or account",
      "No telemetry",
      "Import an existing server folder",
      "Automatic server backups and manual world backups",
    ],
  },
];

const imagePlaceholders = [
  {
    id: 1,
    title: "Server Dashboard",
    aspectRatio: "16/10",
    gradient: "from-accent/20 via-accent/10 to-transparent",
  },
  {
    id: 2,
    title: "Console Interface",
    aspectRatio: "16/9",
    gradient: "from-accent/15 via-accent/5 to-transparent",
  },
  {
    id: 3,
    title: "World Manager",
    aspectRatio: "4/3",
    gradient: "from-accent/10 via-accent/5 to-transparent",
  },
  {
    id: 4,
    title: "Resource Monitoring",
    aspectRatio: "16/10",
    gradient: "from-accent/20 via-accent/10 to-transparent",
  },
  {
    id: 5,
    title: "Plugin Manager",
    aspectRatio: "16/9",
    gradient: "from-accent/15 via-accent/5 to-transparent",
  },
  {
    id: 6,
    title: "File Editor",
    aspectRatio: "16/10",
    gradient: "from-accent/10 via-accent/5 to-transparent",
  },
];

function ImagePlaceholder({
  placeholder,
  index,
}: {
  placeholder: (typeof imagePlaceholders)[0];
  index: number;
}) {
  const ref = useRef(null);
  const isInView = useInView(ref, { once: true, margin: "-100px" });

  return (
    <motion.div
      ref={ref}
      initial={{ opacity: 0, y: 30, scale: 0.95 }}
      animate={isInView ? { opacity: 1, y: 0, scale: 1 } : { opacity: 0, y: 30, scale: 0.95 }}
      transition={{ delay: index * 0.1, type: "spring", stiffness: 100, damping: 25 }}
      className="group relative"
    >
      <div className="relative overflow-hidden rounded-lg border border-border/50 bg-background-secondary/50 backdrop-blur-sm">
        <div
          className={`relative bg-gradient-to-br ${placeholder.gradient}`}
          style={{ aspectRatio: placeholder.aspectRatio }}
        >
          {/* Animated grid pattern */}
          <div
            className="absolute inset-0 opacity-20"
            style={{
              backgroundImage: `
                linear-gradient(rgba(46, 242, 162, 0.1) 1px, transparent 1px),
                linear-gradient(90deg, rgba(46, 242, 162, 0.1) 1px, transparent 1px)
              `,
              backgroundSize: "20px 20px",
            }}
          />

          {/* Center content */}
          <div className="absolute inset-0 flex items-center justify-center">
            <div className="space-y-3 text-center">
              <div className="mx-auto flex h-16 w-16 items-center justify-center rounded-lg border-2 border-dashed border-accent/30">
                <svg
                  className="h-8 w-8 text-accent/40"
                  fill="none"
                  viewBox="0 0 24 24"
                  stroke="currentColor"
                >
                  <path
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    strokeWidth={1.5}
                    d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
                  />
                </svg>
              </div>
              <p className="font-mono text-xs uppercase tracking-wider text-text-muted">
                {placeholder.title}
              </p>
            </div>
          </div>

          {/* Shimmer effect */}
          <motion.div
            className="absolute inset-0 bg-gradient-to-r from-transparent via-accent/5 to-transparent"
            animate={{
              x: ["-100%", "100%"],
            }}
            transition={{
              duration: 3,
              repeat: Infinity,
              repeatDelay: 2,
              ease: "easeInOut",
            }}
          />
        </div>

        {/* Hover overlay */}
        <div className="absolute inset-0 bg-accent/5 opacity-0 transition-opacity duration-300 group-hover:opacity-100" />
      </div>
    </motion.div>
  );
}

export default function SoftwarePage() {
  const heroImageRef = useRef(null);
  const heroImageInView = useInView(heroImageRef, { once: true, margin: "-100px" });
  // The chosen download; the donation note is shown before it starts.
  const [download, setDownload] = useState<string | null>(null);

  return (
    <div className="mx-auto w-full max-w-7xl px-4 py-24 sm:px-6 lg:px-8 lg:py-32">
      <DonateBeforeDownloadModal
        open={download !== null}
        onClose={() => setDownload(null)}
        onContinueToDownload={() =>
          window.open(download ?? GITHUB_RELEASES_URL, "_blank", "noopener,noreferrer")
        }
      />
      <motion.div
        initial={{ opacity: 0, y: 20 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ type: "spring", stiffness: 100, damping: 25 }}
        className="mb-12"
      >
        <Link
          href="/"
          className="mb-8 inline-flex items-center gap-2 font-mono text-sm text-text-secondary transition-colors hover:text-accent"
        >
          ← Back to Overview
        </Link>
        <div className="mb-4 flex items-center gap-4">
          <h1 className="font-mono text-4xl font-semibold tracking-tight text-text-primary sm:text-5xl lg:text-6xl">
            SERVER MANAGER
          </h1>
          <motion.span
            initial={{ opacity: 0, scale: 0.8 }}
            animate={{ opacity: 1, scale: 1 }}
            transition={{ delay: 0.2, type: "spring", stiffness: 200, damping: 20 }}
            className="inline-flex items-center gap-1.5 rounded-full border border-accent/40 bg-accent/15 px-3 py-1 font-mono text-xs uppercase tracking-wider text-accent"
          >
            <span className="relative flex h-1.5 w-1.5">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-accent opacity-75"></span>
              <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-accent"></span>
            </span>
            Early access
          </motion.span>
        </div>
        <p className="mb-8 max-w-3xl text-lg leading-relaxed text-text-secondary sm:text-xl">
          Desktop application for creating and managing Minecraft servers. Handles server lifecycle,
          world management, backups, and version control. All data stored locally on host machine.
        </p>
        <div className="flex flex-wrap items-center gap-4">
          {DOWNLOADS.map((d) => (
            <motion.button
              key={d.file}
              type="button"
              onClick={() => setDownload(d.url)}
              className="inline-flex items-center gap-2 rounded-lg border border-accent bg-accent/10 px-6 py-3 font-mono text-sm uppercase tracking-wider text-accent transition-colors hover:border-accent/80 hover:bg-accent/20"
              whileHover={{ scale: 1.02 }}
              whileTap={{ scale: 0.98 }}
            >
              Download for {d.label}
            </motion.button>
          ))}
          <span className="w-full font-mono text-xs uppercase tracking-wider text-text-muted">
            Early access · newest release from GitHub ·{" "}
            <a href={GITHUB_RELEASES_URL} className="underline hover:text-accent">
              all files and patch notes
            </a>
          </span>
          <p className="w-full max-w-3xl rounded-lg border border-border bg-background-secondary/50 p-4 text-sm leading-relaxed text-text-secondary">
            <strong className="text-text-primary">Mac: may or may not work.</strong> Windows and
            Linux are tested by us. Last version tested by hand on a real Mac: none yet. Mac
            releases are built and click-tested automatically, which cannot catch everything, and
            macOS blocks the app the first time you open it because it is not signed by Apple.
            Something not working?{" "}
            <a
              href="https://github.com/404twillCODE/Nodexity/issues/new/choose"
              className="underline hover:text-accent"
            >
              Open an issue on GitHub
            </a>
            .
          </p>
        </div>
      </motion.div>

      {/* Hero Image Section */}
      <motion.div
        ref={heroImageRef}
        initial={{ opacity: 0, y: 40 }}
        animate={heroImageInView ? { opacity: 1, y: 0 } : { opacity: 0, y: 40 }}
        transition={{ type: "spring", stiffness: 100, damping: 25 }}
        className="mb-16"
      >
        <div className="relative overflow-hidden rounded-xl border border-border/50 bg-background-secondary/50 backdrop-blur-sm">
          <div className="relative aspect-[21/9] bg-gradient-to-br from-accent/20 via-accent/10 to-transparent">
            {/* Animated grid pattern */}
            <div
              className="absolute inset-0 opacity-30"
              style={{
                backgroundImage: `
                  linear-gradient(rgba(46, 242, 162, 0.15) 1px, transparent 1px),
                  linear-gradient(90deg, rgba(46, 242, 162, 0.15) 1px, transparent 1px)
                `,
                backgroundSize: "30px 30px",
              }}
            />

            {/* Center content */}
            <div className="absolute inset-0 flex items-center justify-center">
              <div className="space-y-4 text-center">
                <div className="mx-auto flex h-24 w-24 items-center justify-center rounded-xl border-2 border-dashed border-accent/40 bg-background/20 backdrop-blur-sm">
                  <svg
                    className="h-12 w-12 text-accent/50"
                    fill="none"
                    viewBox="0 0 24 24"
                    stroke="currentColor"
                  >
                    <path
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      strokeWidth={1.5}
                      d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"
                    />
                  </svg>
                </div>
                <div>
                  <p className="mb-1 font-mono text-sm uppercase tracking-wider text-text-muted">
                    Application Preview
                  </p>
                  <p className="text-xs text-text-muted/60">Screenshot coming soon</p>
                </div>
              </div>
            </div>

            {/* Shimmer effect */}
            <motion.div
              className="absolute inset-0 bg-gradient-to-r from-transparent via-accent/10 to-transparent"
              animate={{
                x: ["-100%", "100%"],
              }}
              transition={{
                duration: 4,
                repeat: Infinity,
                repeatDelay: 3,
                ease: "easeInOut",
              }}
            />
          </div>
        </div>
      </motion.div>

      {/* Image Gallery Section */}
      <motion.div
        initial={{ opacity: 0, y: 20 }}
        whileInView={{ opacity: 1, y: 0 }}
        viewport={{ once: true, margin: "-100px" }}
        transition={{ type: "spring", stiffness: 100, damping: 25 }}
        className="mb-16"
      >
        <h2 className="mb-6 font-mono text-2xl font-semibold text-text-primary">
          Interface Previews
        </h2>
        <div className="grid grid-cols-1 gap-6 md:grid-cols-2 lg:grid-cols-3">
          {imagePlaceholders.map((placeholder, index) => (
            <ImagePlaceholder key={placeholder.id} placeholder={placeholder} index={index} />
          ))}
        </div>
      </motion.div>

      <div className="space-y-8">
        {features.map((feature, index) => (
          <motion.div
            key={feature.title}
            initial={{ opacity: 0, y: 20 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ delay: index * 0.1, type: "spring", stiffness: 100, damping: 25 }}
            className="system-card p-8"
          >
            <h2 className="mb-3 font-mono text-2xl font-semibold text-text-primary">
              {feature.title}
            </h2>
            <p className="mb-4 text-base leading-relaxed text-text-secondary">
              {feature.description}
            </p>
            <div className="space-y-2 border-t border-border pt-4">
              {feature.details.map((detail, detailIndex) => (
                <div key={detailIndex} className="flex items-start gap-3">
                  <span className="mt-0.5 text-accent">→</span>
                  <span className="text-sm leading-relaxed text-text-secondary">{detail}</span>
                </div>
              ))}
            </div>
          </motion.div>
        ))}
      </div>
    </div>
  );
}
