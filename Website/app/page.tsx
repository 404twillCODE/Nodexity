"use client";

import { motion, useInView, useScroll, useTransform, AnimatePresence } from "framer-motion";
import { useRef, useState, useEffect, useCallback } from "react";
import Link from "next/link";
import BootSequence from "@/components/BootSequence";
import NodexityTyping from "@/components/NodexityTyping";
import { useWebsiteSettings } from "@/components/WebsiteSettingsProvider";
import { useBootComplete } from "@/components/BootCompleteContext";
import DonateBeforeDownloadModal, {
  GITHUB_RELEASES_URL,
} from "@/components/DonateBeforeDownloadModal";

// Hook to track scroll direction
function useScrollDirection() {
  const [scrollDirection, setScrollDirection] = useState<"up" | "down">("down");
  const lastScrollYRef = useRef(0);
  const directionRef = useRef<"up" | "down">("down");
  const tickingRef = useRef(false);

  useEffect(() => {
    const threshold = 10;

    const update = () => {
      tickingRef.current = false;
      const scrollY = window.scrollY || 0;
      const diff = scrollY - lastScrollYRef.current;

      // Only update direction if movement is meaningful
      if (Math.abs(diff) > threshold) {
        const nextDirection: "up" | "down" = diff > 0 ? "down" : "up";
        if (nextDirection !== directionRef.current) {
          directionRef.current = nextDirection;
          setScrollDirection(nextDirection);
        }
        lastScrollYRef.current = scrollY;
      }
    };

    const onScroll = () => {
      if (!tickingRef.current) {
        tickingRef.current = true;
        window.requestAnimationFrame(update);
      }
    };

    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  return scrollDirection;
}

function AnimatedSection({
  children,
  className,
  bootComplete,
  id,
  scrollDirection = "down",
}: {
  children: React.ReactNode;
  className?: string;
  bootComplete?: boolean;
  id?: string;
  scrollDirection?: "up" | "down";
}) {
  const ref = useRef(null);
  const isInView = useInView(ref, { once: true, margin: "-100px" });
  const variants = {
    // Scroll-down: enter from below; Scroll-up: enter from above (same animation, reversed)
    initial: (dir: "up" | "down") => ({ opacity: 0, y: dir === "up" ? -50 : 50 }),
    animate: { opacity: 1, y: 0 },
  };

  return (
    <motion.div
      ref={ref}
      id={id}
      custom={scrollDirection}
      initial="initial"
      animate={bootComplete && isInView ? "animate" : "initial"}
      variants={variants}
      transition={{
        type: "spring",
        stiffness: 100,
        damping: 15,
        mass: 0.8,
        delay: 0,
      }}
      className={className}
    >
      {children}
    </motion.div>
  );
}

function FloatingCard({
  children,
  delay = 0,
  bootComplete = false,
}: {
  children: React.ReactNode;
  delay?: number;
  bootComplete?: boolean;
}) {
  return <>{children}</>;
}

const allFeatures = [
  "Create servers with multiple server types (Paper, Spigot, Vanilla, Fabric, Forge, and more)",
  "Full server lifecycle management (start, stop, restart, kill)",
  "Integrated server console with command execution and real time output",
  "World manager: create, switch, rename, back up and restore worlds",
  "Plugin manager: install from Modrinth, turn off and on, and update",
  "File editor for configuration files and world data",
  "Resource monitoring with CPU, RAM, and disk usage tracking",
  "Local first: all data on your machine, no cloud dependencies",
];

const defaultFeatures = [
  "Create servers with multiple server types (Paper, Spigot, Vanilla, Fabric, Forge, and more)",
  "Integrated server console with command execution and real time output",
  "Local first: all data on your machine, no cloud dependencies",
];

function FeatureList() {
  const [isExpanded, setIsExpanded] = useState(false);
  const hiddenFeatures = allFeatures.filter((f) => !defaultFeatures.includes(f));

  return (
    <div className="space-y-3 border-t border-border pt-6">
      {/* Always show default features */}
      {defaultFeatures.map((feature, index) => (
        <motion.div
          key={feature}
          initial={{ opacity: 0, x: -10 }}
          whileInView={{ opacity: 1, x: 0 }}
          viewport={{ once: false }}
          transition={{ delay: 0.1 + index * 0.1, type: "spring", stiffness: 200, damping: 25 }}
          className="flex items-start gap-3"
        >
          <span className="mt-0.5 text-accent">→</span>
          <span className="text-sm leading-relaxed text-text-secondary sm:text-base">
            {feature}
          </span>
        </motion.div>
      ))}

      {/* Expandable hidden features */}
      <AnimatePresence mode="wait">
        {isExpanded && (
          <motion.div
            key="expanded-features"
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            transition={{ duration: 0.3, ease: "easeInOut" }}
            className="space-y-3 overflow-hidden"
          >
            {hiddenFeatures.map((feature, index) => (
              <motion.div
                key={feature}
                initial={{ opacity: 0, x: -10 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: -10 }}
                transition={{
                  delay: index * 0.05,
                  type: "spring",
                  stiffness: 200,
                  damping: 25,
                }}
                className="flex items-start gap-3"
              >
                <span className="mt-0.5 text-accent">→</span>
                <span className="text-sm leading-relaxed text-text-secondary sm:text-base">
                  {feature}
                </span>
              </motion.div>
            ))}
          </motion.div>
        )}
      </AnimatePresence>

      <motion.button
        onClick={() => setIsExpanded(!isExpanded)}
        className="mt-4 flex items-center gap-2 font-mono text-xs uppercase tracking-wider text-accent transition-colors hover:text-accent/80"
        whileHover={{ x: 4 }}
        whileTap={{ scale: 0.95 }}
        transition={{ type: "spring", stiffness: 300, damping: 25 }}
      >
        <motion.span
          animate={{ rotate: isExpanded ? 180 : 0 }}
          transition={{ duration: 0.3, ease: "easeInOut" }}
          className="inline-block"
        >
          ▼
        </motion.span>
        {isExpanded ? "Show Less" : "Show More Features"}
      </motion.button>
    </div>
  );
}

export default function Home() {
  const heroRef = useRef(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const { settings } = useWebsiteSettings();
  const { setBootComplete: setGlobalBootComplete } = useBootComplete();
  const [bootComplete, setBootComplete] = useState(!settings.showBootSequence);
  const [donateModalOpen, setDonateModalOpen] = useState(false);

  useEffect(() => {
    if (!settings.showBootSequence) setBootComplete(true);
  }, [settings.showBootSequence]);

  const handleBootComplete = useCallback(() => {
    setBootComplete(true);
    setGlobalBootComplete(true);
  }, [setGlobalBootComplete]);

  const scrollDirection = useScrollDirection();

  // Helper delay (keep stable; direction reversal handled by motion offset)
  const getDelay = (baseDelay: number, maxDelay: number = 0.4) => {
    return baseDelay;
  };

  const { scrollYProgress: containerScroll } = useScroll({
    target: containerRef,
    offset: ["start start", "end end"],
  });

  const { scrollYProgress: heroScroll } = useScroll({
    target: heroRef,
    offset: ["start start", "end start"],
  });

  const backgroundY = useTransform(heroScroll, [0, 1], ["0%", "30%"]);
  const dividerOpacity = useTransform(containerScroll, [0, 0.1, 0.9, 1], [0, 1, 1, 0.8]);

  // Hoisted parallax transforms (moved out of JSX to satisfy React hooks rules)
  const heroOverlayY = useTransform(containerScroll, [0, 1], ["0%", "10%"]);
  const sectionBgY12 = useTransform(containerScroll, [0, 1], ["0%", "12%"]);
  const sectionBgY8 = useTransform(containerScroll, [0, 1], ["0%", "8%"]);

  return (
    <div ref={containerRef} className="relative flex flex-col">
      {settings.showBootSequence && <BootSequence onComplete={handleBootComplete} />}
      <DonateBeforeDownloadModal
        open={donateModalOpen}
        onClose={() => setDonateModalOpen(false)}
        onContinueToDownload={() =>
          window.open(GITHUB_RELEASES_URL, "_blank", "noopener,noreferrer")
        }
      />

      {/* Hero Section */}
      <section ref={heroRef} className="full-width-section relative overflow-hidden">
        <motion.div style={{ y: backgroundY }} className="section-background depth-layer" />
        <motion.div
          style={{ y: heroOverlayY }}
          className="pointer-events-none absolute inset-0 opacity-20"
        >
          <div
            className="h-full w-full"
            style={{
              backgroundImage: `
                radial-gradient(circle at 20% 30%, rgba(46, 242, 162, 0.01) 0%, transparent 50%),
                radial-gradient(circle at 80% 70%, rgba(46, 242, 162, 0.01) 0%, transparent 50%)
              `,
            }}
          />
        </motion.div>
        <div className="section-content mx-auto w-full max-w-7xl px-4 py-32 sm:px-6 lg:px-8 lg:py-48">
          {bootComplete && (
            <div className="flex flex-col items-center text-center">
              <motion.div
                initial={{ opacity: 0 }}
                animate={{ opacity: 1 }}
                transition={{ duration: 0.8, ease: [0.4, 0, 0.2, 1] }}
                className="mb-12"
              >
                <NodexityTyping />
              </motion.div>
              <motion.div
                initial={{ opacity: 0, y: 30 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{
                  delay: 0.5,
                  type: "spring",
                  stiffness: 100,
                  damping: 15,
                }}
                className="max-w-3xl space-y-8"
              >
                <motion.p
                  initial={{ opacity: 0, y: 20 }}
                  animate={
                    bootComplete
                      ? {
                          opacity: 1,
                        }
                      : { opacity: 0, y: 20 }
                  }
                  transition={{
                    delay: 0.3,
                    duration: 0.8,
                    ease: [0.4, 0, 0.2, 1],
                  }}
                  className="relative font-mono text-base leading-relaxed text-text-secondary sm:text-lg lg:text-xl"
                >
                  <span className="block">
                    Nodexity is a local first Minecraft server stack: desktop app to run and manage
                    servers, with a launcher and hosting options on the way. Your worlds and data
                    stay on your machine unless you choose otherwise.
                  </span>
                </motion.p>
                <motion.div
                  initial={{ opacity: 0, y: 20 }}
                  animate={
                    bootComplete
                      ? {
                          opacity: 1,
                        }
                      : { opacity: 0, y: 20 }
                  }
                  transition={{
                    delay: 0.5,
                    duration: 0.8,
                    ease: [0.4, 0, 0.2, 1],
                  }}
                  className="flex justify-center gap-4 border-t border-border pt-8"
                >
                  <div>
                    <a
                      href="https://github.com/404twillCODE/Nodexity"
                      target="_blank"
                      rel="noopener noreferrer"
                      className="btn-secondary block"
                    >
                      <span className="relative z-20 font-mono">DOCUMENTATION</span>
                    </a>
                  </div>
                  <div>
                    <a
                      href="https://discord.gg/rFJeUQ6CbE"
                      target="_blank"
                      rel="noopener noreferrer"
                      className="btn-discord block"
                    >
                      <span className="relative z-20 font-mono">JOIN DISCORD</span>
                    </a>
                  </div>
                </motion.div>
                <motion.div
                  initial={{ opacity: 0, y: 20 }}
                  animate={
                    bootComplete
                      ? {
                          opacity: 1,
                        }
                      : { opacity: 0, y: 20 }
                  }
                  transition={{
                    delay: 0.7,
                    duration: 0.8,
                    ease: [0.4, 0, 0.2, 1],
                  }}
                  className="mx-auto grid w-full max-w-xl grid-cols-1 gap-8 border-t border-border pt-8 text-left sm:grid-cols-2"
                >
                  <div>
                    <div>
                      <div className="mb-3 font-mono text-xs uppercase tracking-wider text-text-muted">
                        In Development
                      </div>
                      <div className="space-y-2">
                        <motion.div
                          initial={{ opacity: 0, x: -10 }}
                          animate={bootComplete ? { opacity: 1, x: 0 } : {}}
                          transition={{ delay: 0.7, type: "spring", stiffness: 200, damping: 25 }}
                          className="flex items-center gap-2.5"
                        >
                          <div className="h-1.5 w-1.5 rounded-full bg-accent"></div>
                          <span className="font-mono text-sm text-text-secondary">
                            Server Manager
                          </span>
                        </motion.div>
                      </div>
                    </div>
                  </div>
                  <div>
                    <div>
                      <div className="mb-3 font-mono text-xs uppercase tracking-wider text-text-muted">
                        Planned
                      </div>
                      <div className="space-y-2">
                        <motion.div
                          initial={{ opacity: 0, x: -10 }}
                          animate={bootComplete ? { opacity: 1, x: 0 } : {}}
                          transition={{ delay: 0.9, type: "spring", stiffness: 200, damping: 25 }}
                          className="flex items-center gap-2.5"
                        >
                          <div className="h-1.5 w-1.5 rounded-full bg-border"></div>
                          <span className="font-mono text-sm text-text-muted">Launcher</span>
                        </motion.div>
                        <motion.div
                          initial={{ opacity: 0, x: -10 }}
                          animate={bootComplete ? { opacity: 1, x: 0 } : {}}
                          transition={{ delay: 1.0, type: "spring", stiffness: 200, damping: 25 }}
                          className="flex items-center gap-2.5"
                        >
                          <div className="h-1.5 w-1.5 rounded-full bg-border"></div>
                          <span className="font-mono text-sm text-text-muted">Recycle Hosting</span>
                        </motion.div>
                        <motion.div
                          initial={{ opacity: 0, x: -10 }}
                          animate={bootComplete ? { opacity: 1, x: 0 } : {}}
                          transition={{ delay: 1.1, type: "spring", stiffness: 200, damping: 25 }}
                          className="flex items-center gap-2.5"
                        >
                          <div className="h-1.5 w-1.5 rounded-full bg-border"></div>
                          <span className="font-mono text-sm text-text-muted">Premium Hosting</span>
                        </motion.div>
                      </div>
                    </div>
                  </div>
                </motion.div>
              </motion.div>
            </div>
          )}
        </div>
      </section>

      {/* Divider */}
      {bootComplete && (
        <motion.div
          style={{ opacity: dividerOpacity }}
          className="full-width-section relative h-1 overflow-hidden bg-background"
        >
          <motion.div
            initial={{ scaleX: 0 }}
            whileInView={{ scaleX: 1 }}
            viewport={{ once: false }}
            transition={{
              type: "spring",
              stiffness: 50,
              damping: 20,
            }}
            className="block-divider h-full origin-left"
          />
        </motion.div>
      )}

      {/* Module: Server Manager */}
      <AnimatedSection
        bootComplete={bootComplete}
        scrollDirection={scrollDirection}
        id="software-section"
        className="full-width-section relative bg-background-secondary"
      >
        <motion.div style={{ y: sectionBgY12 }} className="section-background depth-layer" />
        <motion.div
          style={{ y: sectionBgY8 }}
          className="pointer-events-none absolute inset-0 opacity-15"
        >
          <div
            className="h-full w-full"
            style={{
              backgroundImage: `
                radial-gradient(circle at 30% 40%, rgba(46, 242, 162, 0.008) 0%, transparent 50%)
              `,
            }}
          />
        </motion.div>
        <div className="section-content mx-auto w-full max-w-7xl px-4 py-24 sm:px-6 lg:px-8 lg:py-32">
          <div className="grid gap-12 lg:grid-cols-2 lg:items-center lg:gap-16">
            <div className="order-1">
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{ type: "spring", stiffness: 100, damping: 25 }}
                className="mb-10"
              >
                <div className="mb-3 flex items-center gap-4">
                  <h2 className="font-mono text-3xl font-semibold tracking-tight text-text-primary sm:text-4xl lg:text-5xl">
                    SERVER MANAGER
                  </h2>
                  <motion.span
                    initial={{ opacity: 0, scale: 0.8 }}
                    whileInView={{ opacity: 1, scale: 1 }}
                    viewport={{ once: false }}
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
              </motion.div>
              <p className="mb-6 text-base leading-relaxed text-text-secondary sm:text-lg">
                A desktop app for creating and managing Minecraft servers. Start, stop, back up, and
                tweak worlds and plugins. Everything runs and stays on your machine.
              </p>
              <FeatureList />
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{
                  delay: getDelay(0.4, 0.4),
                  type: "spring",
                  stiffness: 100,
                  damping: 25,
                }}
                className="mt-8"
              >
                <div className="flex flex-col items-start gap-3">
                  <div className="flex items-center gap-4">
                    <motion.button
                      type="button"
                      onClick={() => setDonateModalOpen(true)}
                      className="btn-primary relative"
                      whileHover={{ scale: 1.02 }}
                      whileTap={{ scale: 0.98 }}
                    >
                      <span className="relative z-20 font-mono">DOWNLOAD</span>
                    </motion.button>
                    <Link href="/software" className="btn-secondary">
                      <span className="relative z-20 font-mono">LEARN MORE</span>
                    </Link>
                  </div>
                  <motion.span
                    initial={{ opacity: 0 }}
                    whileInView={{ opacity: 1 }}
                    viewport={{ once: false }}
                    transition={{ delay: 0.5, duration: 0.5 }}
                    className="flex items-center gap-1.5 font-mono text-xs uppercase tracking-wider text-text-muted"
                  >
                    <span className="relative flex h-1.5 w-1.5">
                      <motion.span
                        animate={{
                          scale: [1, 1.5, 1],
                          opacity: [0.75, 0, 0.75],
                        }}
                        transition={{
                          duration: 2,
                          repeat: Infinity,
                          ease: "easeInOut",
                        }}
                        className="absolute inline-flex h-full w-full rounded-full bg-accent/60"
                      ></motion.span>
                      <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-accent/60"></span>
                    </span>
                    Early access · Windows, macOS and Linux
                  </motion.span>
                </div>
              </motion.div>
            </div>
            <div className="order-2 flex items-center">
              <FloatingCard delay={0.5} bootComplete={bootComplete}>
                <motion.div
                  whileHover={{ y: -4 }}
                  animate={
                    bootComplete
                      ? {
                          y: [0, -3, 0],
                        }
                      : { y: 0 }
                  }
                  transition={{
                    duration: 4,
                    repeat: Infinity,
                    ease: "easeInOut",
                    delay: 0.5,
                  }}
                  className="system-card w-full p-6 opacity-60"
                >
                  <div className="card-content space-y-4">
                    {/* Server Header */}
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-3">
                        <div className="flex h-10 w-10 items-center justify-center rounded border border-accent/20 bg-gradient-to-br from-accent/20 to-accent/5">
                          <svg
                            className="h-5 w-5 text-accent/50"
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
                        <div className="space-y-1">
                          <div className="h-3.5 w-28 rounded bg-text-primary/20"></div>
                          <div className="h-2.5 w-20 rounded bg-text-muted/30"></div>
                        </div>
                      </div>
                      <div className="flex h-6 w-16 items-center justify-center rounded-full bg-accent/30">
                        <div className="h-2 w-2 rounded-full bg-accent"></div>
                      </div>
                    </div>

                    {/* Server Stats */}
                    <div className="grid grid-cols-2 gap-2 border-t border-border pt-3">
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Version
                        </div>
                        <div className="h-3 w-16 rounded bg-text-primary/15"></div>
                      </div>
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Players
                        </div>
                        <div className="h-3 w-12 rounded bg-accent/20"></div>
                      </div>
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">CPU</div>
                        <div className="h-3 w-14 rounded bg-accent/15"></div>
                      </div>
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">RAM</div>
                        <div className="h-3 w-14 rounded bg-text-primary/15"></div>
                      </div>
                    </div>

                    {/* Console Preview */}
                    <div className="border-t border-border pt-3">
                      <div className="mb-2 font-mono text-[10px] uppercase text-text-muted">
                        Console
                      </div>
                      <div className="space-y-1 rounded border border-border/50 bg-background-secondary/50 p-2">
                        <div className="h-2 w-full rounded bg-text-primary/10"></div>
                        <div className="h-2 w-3/4 rounded bg-text-primary/10"></div>
                        <div className="h-2 w-5/6 rounded bg-accent/20"></div>
                      </div>
                    </div>

                    {/* Control Buttons */}
                    <div className="flex gap-2 border-t border-border pt-3">
                      <div className="flex h-8 flex-1 items-center justify-center rounded border border-accent/30 bg-accent/20">
                        <div className="h-3 w-10 rounded bg-accent/40"></div>
                      </div>
                      <div className="flex h-8 w-8 items-center justify-center rounded bg-border/50">
                        <svg
                          className="h-4 w-4 text-text-muted"
                          fill="none"
                          viewBox="0 0 24 24"
                          stroke="currentColor"
                        >
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={2}
                            d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"
                          />
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={2}
                            d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
                          />
                        </svg>
                      </div>
                    </div>
                  </div>
                </motion.div>
              </FloatingCard>
            </div>
          </div>
        </div>
      </AnimatedSection>

      {/* Module: Launcher */}
      <AnimatedSection
        bootComplete={bootComplete}
        scrollDirection={scrollDirection}
        className="full-width-section relative"
      >
        <motion.div style={{ y: sectionBgY12 }} className="section-background depth-layer" />
        <motion.div
          style={{ y: sectionBgY8 }}
          className="pointer-events-none absolute inset-0 opacity-15"
        >
          <div
            className="h-full w-full"
            style={{
              backgroundImage: `
                radial-gradient(circle at 50% 50%, rgba(46, 242, 162, 0.008) 0%, transparent 50%)
              `,
            }}
          />
        </motion.div>
        <div className="section-content mx-auto w-full max-w-7xl px-4 py-24 sm:px-6 lg:px-8 lg:py-32">
          <div className="grid gap-12 lg:grid-cols-2 lg:items-center lg:gap-16">
            <div className="order-1">
              <FloatingCard delay={0.5} bootComplete={bootComplete}>
                <motion.div
                  whileHover={{ y: -4 }}
                  animate={{
                    y: [0, -3, 0],
                  }}
                  transition={{
                    duration: 4,
                    repeat: Infinity,
                    ease: "easeInOut",
                    delay: 0.5,
                  }}
                  className="system-card p-6 opacity-60"
                >
                  <div className="card-content space-y-4">
                    {/* Game Header */}
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-3">
                        <div className="flex h-12 w-12 items-center justify-center rounded-lg border border-accent/20 bg-gradient-to-br from-accent/20 to-accent/5">
                          <svg
                            className="h-6 w-6 text-accent/50"
                            fill="none"
                            viewBox="0 0 24 24"
                            stroke="currentColor"
                          >
                            <path
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              strokeWidth={1.5}
                              d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z"
                            />
                            <path
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              strokeWidth={1.5}
                              d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
                            />
                          </svg>
                        </div>
                        <div className="space-y-1">
                          <div className="h-3.5 w-32 rounded bg-text-primary/20"></div>
                          <div className="h-2.5 w-24 rounded bg-text-muted/30"></div>
                        </div>
                      </div>
                    </div>

                    {/* Profile & Version */}
                    <div className="grid grid-cols-2 gap-3 border-t border-border pt-3">
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Profile
                        </div>
                        <div className="h-3 w-20 rounded bg-border/50"></div>
                      </div>
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Version
                        </div>
                        <div className="h-3 w-16 rounded bg-text-primary/15"></div>
                      </div>
                    </div>

                    {/* Mods List */}
                    <div className="border-t border-border pt-3">
                      <div className="mb-2 font-mono text-[10px] uppercase text-text-muted">
                        Mods
                      </div>
                      <div className="space-y-1.5">
                        <div className="h-2.5 w-full rounded bg-accent/15"></div>
                        <div className="h-2.5 w-4/5 rounded bg-accent/10"></div>
                        <div className="h-2.5 w-3/4 rounded bg-text-primary/10"></div>
                      </div>
                    </div>

                    {/* Play Button */}
                    <div className="border-t border-border pt-2">
                      <div className="flex h-10 w-full items-center justify-center rounded border border-accent/30 bg-accent/20">
                        <div className="flex items-center gap-2">
                          <svg
                            className="h-4 w-4 text-accent/60"
                            fill="none"
                            viewBox="0 0 24 24"
                            stroke="currentColor"
                          >
                            <path
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              strokeWidth={2}
                              d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z"
                            />
                          </svg>
                          <div className="h-3 w-16 rounded bg-accent/40"></div>
                        </div>
                      </div>
                    </div>
                  </div>
                </motion.div>
              </FloatingCard>
            </div>
            <div className="order-2">
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{ type: "spring", stiffness: 100, damping: 25 }}
                className="mb-10"
              >
                <div className="mb-3 flex items-center gap-4">
                  <h2 className="font-mono text-3xl font-semibold tracking-tight text-text-primary sm:text-4xl lg:text-5xl">
                    LAUNCHER
                  </h2>
                  <motion.span
                    initial={{ opacity: 0, scale: 0.8 }}
                    whileInView={{ opacity: 1, scale: 1 }}
                    viewport={{ once: false }}
                    transition={{
                      delay: getDelay(0.2, 0.2),
                      type: "spring",
                      stiffness: 200,
                      damping: 20,
                    }}
                    className="inline-flex items-center gap-1.5 rounded-full border border-accent/40 bg-accent/15 px-3 py-1 font-mono text-xs uppercase tracking-wider text-accent"
                  >
                    <span className="relative flex h-1.5 w-1.5">
                      <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-accent opacity-75"></span>
                      <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-accent"></span>
                    </span>
                    Planned
                  </motion.span>
                </div>
              </motion.div>
              <p className="mb-6 text-base leading-relaxed text-text-secondary sm:text-lg">
                A custom Minecraft launcher for game installs, mods, and profiles. Planned to work
                hand in hand with the Server Manager so you can run clients and servers from one
                place.
              </p>
              <div className="space-y-3 border-t border-border pt-6">
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.1, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Manage multiple Minecraft versions and installations
                  </span>
                </motion.div>
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.2, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Profile management for different mod configurations
                  </span>
                </motion.div>
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.3, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Direct integration with Nodexity server manager
                  </span>
                </motion.div>
              </div>
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{
                  delay: getDelay(0.4, 0.4),
                  type: "spring",
                  stiffness: 100,
                  damping: 25,
                }}
                className="mt-8"
              >
                <Link href="/launcher" className="btn-secondary">
                  <span className="relative z-20 font-mono">LEARN MORE</span>
                </Link>
              </motion.div>
            </div>
          </div>
        </div>
      </AnimatedSection>

      {/* Module: Recycle Hosting */}
      <AnimatedSection
        bootComplete={bootComplete}
        scrollDirection={scrollDirection}
        className="full-width-section relative bg-background-secondary"
      >
        <div className="section-content mx-auto w-full max-w-7xl px-4 py-24 sm:px-6 lg:px-8 lg:py-32">
          <div className="grid gap-12 lg:grid-cols-2 lg:items-center lg:gap-16">
            <div className="order-1">
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{ type: "spring", stiffness: 100, damping: 25 }}
                className="mb-10"
              >
                <div className="mb-3 flex items-center gap-4">
                  <h2 className="font-mono text-3xl font-semibold tracking-tight text-text-primary sm:text-4xl lg:text-5xl">
                    RECYCLE HOSTING
                  </h2>
                  <motion.span
                    initial={{ opacity: 0, scale: 0.8 }}
                    whileInView={{ opacity: 1, scale: 1 }}
                    viewport={{ once: false }}
                    transition={{
                      delay: getDelay(0.2, 0.2),
                      type: "spring",
                      stiffness: 200,
                      damping: 20,
                    }}
                    className="inline-flex items-center gap-1.5 rounded-full border border-accent/40 bg-accent/15 px-3 py-1 font-mono text-xs uppercase tracking-wider text-accent"
                  >
                    <span className="relative flex h-1.5 w-1.5">
                      <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-accent opacity-75"></span>
                      <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-accent"></span>
                    </span>
                    Planned
                  </motion.span>
                </div>
              </motion.div>
              <p className="mb-6 text-base leading-relaxed text-text-secondary sm:text-lg">
                Hosting on recycled and repurposed hardware. Eco friendly, reliable, and a good fit
                for dev, staging, or smaller projects. Planned.
              </p>
              <div className="space-y-3 border-t border-border pt-6">
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.1, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Repurposed enterprise hardware for reduced environmental impact
                  </span>
                </motion.div>
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.2, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Cost effective pricing for budget conscious projects
                  </span>
                </motion.div>
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.3, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Standard DDoS protection and security features
                  </span>
                </motion.div>
              </div>
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{
                  delay: getDelay(0.4, 0.4),
                  type: "spring",
                  stiffness: 100,
                  damping: 25,
                }}
                className="mt-8"
              >
                <Link href="/hosting#recycle-hosting" className="btn-secondary">
                  <span className="relative z-20 font-mono">LEARN MORE</span>
                </Link>
              </motion.div>
            </div>
            <div className="order-2 flex items-center">
              <FloatingCard delay={0.3} bootComplete={bootComplete}>
                <motion.div
                  whileHover={{ y: -4 }}
                  animate={{
                    y: [0, -3, 0],
                  }}
                  transition={{
                    duration: 4,
                    repeat: Infinity,
                    ease: "easeInOut",
                    delay: 0.3,
                  }}
                  className="system-card w-full p-6 opacity-60"
                >
                  <div className="card-content space-y-4">
                    {/* Hosting Header */}
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-3">
                        <div className="flex h-10 w-10 items-center justify-center rounded border border-accent/20 bg-gradient-to-br from-accent/20 to-accent/5">
                          <svg
                            className="h-5 w-5 text-accent/50"
                            fill="none"
                            viewBox="0 0 24 24"
                            stroke="currentColor"
                          >
                            <path
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              strokeWidth={1.5}
                              d="M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01"
                            />
                          </svg>
                        </div>
                        <div className="space-y-1">
                          <div className="h-3.5 w-28 rounded bg-text-primary/20"></div>
                          <div className="h-2.5 w-20 rounded bg-text-muted/30"></div>
                        </div>
                      </div>
                      <div className="flex h-6 w-14 items-center justify-center rounded-full bg-accent/30">
                        <div className="h-2 w-2 rounded-full bg-accent"></div>
                      </div>
                    </div>

                    {/* Hosting Stats */}
                    <div className="grid grid-cols-2 gap-3 border-t border-border pt-3">
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Region
                        </div>
                        <div className="h-3 w-16 rounded bg-text-primary/15"></div>
                      </div>
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Status
                        </div>
                        <div className="h-3 w-12 rounded bg-border/50"></div>
                      </div>
                    </div>

                    {/* Resources */}
                    <div className="border-t border-border pt-3">
                      <div className="mb-2 font-mono text-[10px] uppercase text-text-muted">
                        Resources
                      </div>
                      <div className="space-y-1.5">
                        <div className="flex items-center justify-between">
                          <span className="text-[10px] text-text-muted">CPU:</span>
                          <div className="h-2 w-20 rounded-full bg-accent/20"></div>
                        </div>
                        <div className="flex items-center justify-between">
                          <span className="text-[10px] text-text-muted">RAM:</span>
                          <div className="h-2 w-16 rounded-full bg-accent/15"></div>
                        </div>
                        <div className="flex items-center justify-between">
                          <span className="text-[10px] text-text-muted">Storage:</span>
                          <div className="h-2 w-24 rounded-full bg-text-primary/10"></div>
                        </div>
                      </div>
                    </div>

                    {/* Action Buttons */}
                    <div className="flex gap-2 border-t border-border pt-3">
                      <div className="flex h-8 flex-1 items-center justify-center rounded border border-accent/30 bg-accent/20">
                        <div className="h-3 w-12 rounded bg-accent/40"></div>
                      </div>
                      <div className="flex h-8 w-8 items-center justify-center rounded bg-border/50">
                        <svg
                          className="h-4 w-4 text-text-muted"
                          fill="none"
                          viewBox="0 0 24 24"
                          stroke="currentColor"
                        >
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={2}
                            d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"
                          />
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={2}
                            d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
                          />
                        </svg>
                      </div>
                    </div>
                  </div>
                </motion.div>
              </FloatingCard>
            </div>
          </div>
        </div>
      </AnimatedSection>

      {/* Module: Premium Hosting */}
      <AnimatedSection
        bootComplete={bootComplete}
        scrollDirection={scrollDirection}
        className="full-width-section relative"
      >
        <motion.div style={{ y: sectionBgY12 }} className="section-background depth-layer" />
        <motion.div
          style={{ y: sectionBgY8 }}
          className="pointer-events-none absolute inset-0 opacity-15"
        >
          <div
            className="h-full w-full"
            style={{
              backgroundImage: `
                radial-gradient(circle at 70% 60%, rgba(46, 242, 162, 0.008) 0%, transparent 50%)
              `,
            }}
          />
        </motion.div>
        <div className="section-content mx-auto w-full max-w-7xl px-4 py-24 sm:px-6 lg:px-8 lg:py-32">
          <div className="grid gap-12 lg:grid-cols-2 lg:items-center lg:gap-16">
            <div className="order-1">
              <FloatingCard delay={0.5} bootComplete={bootComplete}>
                <motion.div
                  whileHover={{ y: -4 }}
                  animate={
                    bootComplete
                      ? {
                          y: [0, -3, 0],
                        }
                      : { y: 0 }
                  }
                  transition={{
                    duration: 4,
                    repeat: Infinity,
                    ease: "easeInOut",
                    delay: 0.5,
                  }}
                  className="system-card w-full p-6 opacity-60"
                >
                  <div className="card-content space-y-4">
                    {/* Hosting Header */}
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-3">
                        <div className="flex h-10 w-10 items-center justify-center rounded border border-accent/20 bg-gradient-to-br from-accent/20 to-accent/5">
                          <svg
                            className="h-5 w-5 text-accent/50"
                            fill="none"
                            viewBox="0 0 24 24"
                            stroke="currentColor"
                          >
                            <path
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              strokeWidth={1.5}
                              d="M5 12h14M5 12a2 2 0 01-2-2V6a2 2 0 012-2h14a2 2 0 012 2v4a2 2 0 01-2 2M5 12a2 2 0 00-2 2v4a2 2 0 002 2h14a2 2 0 002-2v-4a2 2 0 00-2-2m-2-4h.01M17 16h.01"
                            />
                          </svg>
                        </div>
                        <div className="space-y-1">
                          <div className="h-3.5 w-28 rounded bg-text-primary/20"></div>
                          <div className="h-2.5 w-20 rounded bg-text-muted/30"></div>
                        </div>
                      </div>
                      <div className="flex h-6 w-14 items-center justify-center rounded-full bg-accent/30">
                        <div className="h-2 w-2 rounded-full bg-accent"></div>
                      </div>
                    </div>

                    {/* Hosting Stats */}
                    <div className="grid grid-cols-2 gap-3 border-t border-border pt-3">
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Region
                        </div>
                        <div className="h-3 w-16 rounded bg-text-primary/15"></div>
                      </div>
                      <div className="space-y-1">
                        <div className="font-mono text-[10px] uppercase text-text-muted">
                          Status
                        </div>
                        <div className="h-3 w-12 rounded bg-border/50"></div>
                      </div>
                    </div>

                    {/* Resources */}
                    <div className="border-t border-border pt-3">
                      <div className="mb-2 font-mono text-[10px] uppercase text-text-muted">
                        Resources
                      </div>
                      <div className="space-y-1.5">
                        <div className="flex items-center justify-between">
                          <span className="text-[10px] text-text-muted">CPU:</span>
                          <div className="h-2 w-20 rounded-full bg-accent/20"></div>
                        </div>
                        <div className="flex items-center justify-between">
                          <span className="text-[10px] text-text-muted">RAM:</span>
                          <div className="h-2 w-16 rounded-full bg-accent/15"></div>
                        </div>
                        <div className="flex items-center justify-between">
                          <span className="text-[10px] text-text-muted">Storage:</span>
                          <div className="h-2 w-24 rounded-full bg-text-primary/10"></div>
                        </div>
                      </div>
                    </div>

                    {/* Action Buttons */}
                    <div className="flex gap-2 border-t border-border pt-3">
                      <div className="flex h-8 flex-1 items-center justify-center rounded border border-accent/30 bg-accent/20">
                        <div className="h-3 w-12 rounded bg-accent/40"></div>
                      </div>
                      <div className="flex h-8 w-8 items-center justify-center rounded bg-border/50">
                        <svg
                          className="h-4 w-4 text-text-muted"
                          fill="none"
                          viewBox="0 0 24 24"
                          stroke="currentColor"
                        >
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={2}
                            d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z"
                          />
                          <path
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            strokeWidth={2}
                            d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"
                          />
                        </svg>
                      </div>
                    </div>
                  </div>
                </motion.div>
              </FloatingCard>
            </div>
            <div className="order-2">
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{ type: "spring", stiffness: 100, damping: 25 }}
                className="mb-10"
              >
                <div className="mb-3 flex items-center gap-4">
                  <h2 className="font-mono text-3xl font-semibold tracking-tight text-text-primary sm:text-4xl lg:text-5xl">
                    PREMIUM HOSTING
                  </h2>
                  <motion.span
                    initial={{ opacity: 0, scale: 0.8 }}
                    whileInView={{ opacity: 1, scale: 1 }}
                    viewport={{ once: false }}
                    transition={{
                      delay: getDelay(0.2, 0.2),
                      type: "spring",
                      stiffness: 200,
                      damping: 20,
                    }}
                    className="inline-flex items-center gap-1.5 rounded-full border border-accent/40 bg-accent/15 px-3 py-1 font-mono text-xs uppercase tracking-wider text-accent"
                  >
                    <span className="relative flex h-1.5 w-1.5">
                      <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-accent opacity-75"></span>
                      <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-accent"></span>
                    </span>
                    Planned
                  </motion.span>
                </div>
              </motion.div>
              <p className="mb-6 text-base leading-relaxed text-text-secondary sm:text-lg">
                Hosting built for heavier workloads: strong performance, reliability, and support on
                a global edge network. Planned.
              </p>
              <div className="space-y-3 border-t border-border pt-6">
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.1, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Global edge network with 50+ locations worldwide
                  </span>
                </motion.div>
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.2, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Dedicated resources with guaranteed performance SLAs
                  </span>
                </motion.div>
                <motion.div
                  initial={{ opacity: 0, x: -10 }}
                  whileInView={{ opacity: 1, x: 0 }}
                  viewport={{ once: false }}
                  transition={{
                    delay: getDelay(0.3, 0.3),
                    type: "spring",
                    stiffness: 200,
                    damping: 25,
                  }}
                  className="flex items-start gap-3"
                >
                  <span className="mt-0.5 text-text-muted">→</span>
                  <span className="text-sm leading-relaxed text-text-muted sm:text-base">
                    Built in CDN and DDoS protection
                  </span>
                </motion.div>
              </div>
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                whileInView={{ opacity: 1, y: 0 }}
                viewport={{ once: false }}
                transition={{
                  delay: getDelay(0.4, 0.4),
                  type: "spring",
                  stiffness: 100,
                  damping: 25,
                }}
                className="mt-8"
              >
                <Link href="/hosting" className="btn-secondary">
                  <span className="relative z-20 font-mono">LEARN MORE</span>
                </Link>
              </motion.div>
            </div>
          </div>
        </div>
      </AnimatedSection>

      {/* Module: Philosophy */}
      <AnimatedSection
        bootComplete={bootComplete}
        scrollDirection={scrollDirection}
        className="full-width-section relative bg-background-secondary"
      >
        <div className="section-content mx-auto w-full max-w-4xl px-4 py-24 sm:px-6 lg:px-8 lg:py-32">
          <motion.div
            initial={{ opacity: 0, y: 20 }}
            whileInView={{ opacity: 1, y: 0 }}
            viewport={{ once: false }}
            transition={{ type: "spring", stiffness: 100, damping: 25 }}
            className="mb-10"
          >
            <h2 className="font-mono text-3xl font-semibold tracking-tight text-text-primary sm:text-4xl lg:text-5xl">
              PHILOSOPHY
            </h2>
          </motion.div>
          <div className="space-y-6 text-base leading-relaxed text-text-secondary sm:text-lg">
            <motion.p
              initial={{ opacity: 0, y: 20 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ once: false }}
              transition={{
                delay: getDelay(0.1, 0.3),
                type: "spring",
                stiffness: 100,
                damping: 25,
              }}
            >
              Right now we’re focused on the{" "}
              <strong className="text-text-primary">Server Manager</strong> (in development). Next
              up we’re planning the <strong className="text-text-primary">Launcher</strong>, then{" "}
              <strong className="text-text-primary">Recycle Hosting</strong> and{" "}
              <strong className="text-text-primary">Premium Hosting</strong>. We build software
              first; hosting comes when it’s ready.
            </motion.p>
            <motion.p
              initial={{ opacity: 0, y: 20 }}
              whileInView={{ opacity: 1, y: 0 }}
              viewport={{ once: false }}
              transition={{
                delay: getDelay(0.2, 0.3),
                type: "spring",
                stiffness: 100,
                damping: 25,
              }}
            >
              We believe in local first: your server data stays on your hardware by default. No lock
              in. When we add hosting, Recycle will use repurposed hardware to cut waste; Premium
              will be for when you need more power. You choose.
            </motion.p>
          </div>
          <motion.div
            initial={{ opacity: 0, y: 20 }}
            whileInView={{ opacity: 1, y: 0 }}
            viewport={{ once: false }}
            transition={{ delay: getDelay(0.3, 0.3), type: "spring", stiffness: 100, damping: 25 }}
            className="mt-10 grid grid-cols-3 gap-8 border-t border-border pt-10"
          >
            <div>
              <div className="mb-2 text-xs uppercase tracking-wider text-text-muted">
                In dev now
              </div>
              <div className="text-xl font-semibold text-accent sm:text-2xl">Server Manager</div>
            </div>
            <div>
              <div className="mb-2 text-xs uppercase tracking-wider text-text-muted">Your data</div>
              <div className="text-xl font-semibold text-accent sm:text-2xl">Stays local</div>
            </div>
            <div>
              <div className="mb-2 text-xs uppercase tracking-wider text-text-muted">
                Coming later
              </div>
              <div className="text-xl font-semibold text-accent sm:text-2xl">
                Launcher &amp; hosting
              </div>
            </div>
          </motion.div>
        </div>
      </AnimatedSection>
    </div>
  );
}
