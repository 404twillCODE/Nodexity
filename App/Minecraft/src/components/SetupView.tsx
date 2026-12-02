import { AnimatePresence, motion, useReducedMotion } from "framer-motion";
import { useEffect, useState } from "react";
import "./SetupView.css";

type SystemInfo = Awaited<ReturnType<NonNullable<Window["electronAPI"]>["server"]["getSystemInfo"]>>;
type JavaStatus = { installed: boolean; version: string | null };

const stages = [
  { name: "CPU", title: "Detecting CPU", description: "Getting to know the processor behind your servers." },
  { name: "Memory", title: "Detecting memory", description: "Checking how much room your servers have to run." },
  { name: "Storage", title: "Detecting storage", description: "Finding a home for your servers, worlds, and backups." },
  { name: "Java", title: "Checking Java", description: "Looking for the runtime that powers Minecraft." },
];

function ScanIcon({ kind, className = "" }: { kind: number; className?: string }) {
  return (
    <svg className={className} width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {kind === 0 ? <><rect x="6" y="6" width="12" height="12" rx="2" /><rect x="9" y="9" width="6" height="6" rx="1" /><path d="M9 3v3m6-3v3M9 18v3m6-3v3M3 9h3m-3 6h3m12-6h3m-3 6h3" /></>
        : kind === 1 ? <><rect x="3" y="6" width="18" height="11" rx="2" /><path d="M7 10v3m5-3v3m5-3v3M6 17v3m4-3v3m4-3v3m4-3v3" /></>
        : kind === 2 ? <><rect x="4" y="3" width="16" height="18" rx="2" /><circle cx="12" cy="10" r="4" /><path d="m12 10 4 4M8 18h.01M11 18h5" /></>
        : kind === 3 ? <><path d="M5 10h12v5a5 5 0 0 1-5 5h-2a5 5 0 0 1-5-5Zm12 1h1a3 3 0 0 1 0 6h-1M9 3c-3 2 3 2 0 5m5-5c-3 2 3 2 0 5M4 22h15" /></>
        : <path d="m5 12 4 4L19 6" />}
    </svg>
  );
}

function UsageBar({ used, total, label, animate }: { used: number; total: number; label: string; animate: boolean }) {
  const percentage = total > 0 ? Math.max(0, Math.min(100, used / total * 100)) : 0;
  return (
    <div className="scan-usage" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(percentage)}>
      <motion.div initial={{ width: animate ? 0 : `${percentage}%` }} animate={{ width: `${percentage}%` }} transition={{ duration: animate ? 0.8 : 0, ease: "easeOut" }} />
    </div>
  );
}

export default function SetupView({ onNext }: { onNext: () => void }) {
  const reduceMotion = useReducedMotion();
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [java, setJava] = useState<JavaStatus | null>(null);
  const [javaError, setJavaError] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [activeStage, setActiveStage] = useState(0);
  const [revealedCount, setRevealedCount] = useState(0);
  const [rechecking, setRechecking] = useState(false);
  const complete = activeStage === stages.length;
  const ready = complete && !!java?.installed;

  useEffect(() => {
    let cancelled = false;
    const detect = async () => {
      const api = window.electronAPI?.server;
      if (!api) {
        setError("Open Nodexity on your desktop to scan this computer.");
        return;
      }
      const [hardware, runtime] = await Promise.allSettled([api.getSystemInfo(), api.checkJava()]);
      if (cancelled) return;
      if (hardware.status === "rejected") {
        setError("We couldn’t read your system information. Try the scan again.");
        return;
      }
      setSystemInfo(hardware.value);
      if (runtime.status === "fulfilled") setJava(runtime.value);
      else {
        setJava({ installed: false, version: null });
        setJavaError(true);
      }
    };
    void detect();
    return () => { cancelled = true; };
  }, [attempt]);

  useEffect(() => {
    if (!systemInfo || error || complete) return;
    // Introduce the component first, reveal its real result, then give it time to be read.
    const reveal = setTimeout(() => setRevealedCount(activeStage + 1), reduceMotion ? 100 : 1000);
    const advance = setTimeout(() => setActiveStage((stage) => stage + 1), reduceMotion ? 900 : 3100);
    return () => { clearTimeout(reveal); clearTimeout(advance); };
  }, [activeStage, systemInfo, error, complete, reduceMotion]);

  const retry = () => {
    setError(null);
    setJavaError(false);
    setSystemInfo(null);
    setJava(null);
    setActiveStage(0);
    setRevealedCount(0);
    setAttempt((value) => value + 1);
  };

  const recheckJava = async () => {
    const api = window.electronAPI?.server;
    if (!api) return;
    setRechecking(true);
    try {
      setJava(await api.checkJava());
      setJavaError(false);
    } catch {
      setJavaError(true);
    } finally {
      setRechecking(false);
    }
  };

  const title = error ? "Let’s try that again" : complete ? (ready ? "System scan complete" : "One more thing: Java") : stages[activeStage].title;
  const description = error || (complete
    ? ready ? "Your system is detected. Next, choose how you want to set up Nodexity." : "Your hardware is ready. Install Java, then check again to continue."
    : stages[activeStage].description);

  return (
    <motion.main initial={{ opacity: 0 }} animate={{ opacity: 1 }} className="setup-scan">
      <section className="scan-shell" aria-label="First-time system setup">
        <header className="scan-header">
          <div className="scan-brand"><span className="scan-brand-mark"><ScanIcon kind={0} /></span> NODEXITY</div>
          <span className="scan-eyebrow">FIRST-TIME SETUP <span>/</span> 01</span>
        </header>

        <div className="scan-body custom-scrollbar">
          <div className="scan-intro"><span className="scan-eyebrow">WELCOME TO NODEXITY</span><span className="scan-private">Local scan · stays on this computer</span></div>
          <div className="scan-hero">
            <div className={`scan-emblem ${!complete && !error && !reduceMotion ? "is-scanning" : ""} ${complete && !ready ? "needs-java" : ""}`}>
              <AnimatePresence mode="wait" initial={false}>
                <motion.span key={complete ? "complete" : activeStage} initial={{ opacity: 0, scale: reduceMotion ? 1 : 0.8 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: reduceMotion ? 1 : 0.8 }} transition={{ duration: reduceMotion ? 0 : 0.25 }}>
                  <ScanIcon kind={complete && ready ? 4 : Math.min(activeStage, 3)} />
                </motion.span>
              </AnimatePresence>
            </div>
            <div className="scan-heading-area" aria-live="polite" aria-atomic="true">
              <AnimatePresence mode="wait" initial={false}>
                <motion.div key={title} initial={{ opacity: 0, y: reduceMotion ? 0 : 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: reduceMotion ? 0 : -10 }} transition={{ duration: reduceMotion ? 0 : 0.25 }}>
                  <h1>{title}</h1>
                  <p>{description}</p>
                </motion.div>
              </AnimatePresence>
            </div>
          </div>

          <ol className="scan-stages" aria-label="System scan progress">
            {stages.map((stage, index) => {
              const done = revealedCount > index;
              const active = !complete && activeStage === index;
              const warning = done && index === 3 && !java?.installed;
              return <li key={stage.name} className={`${done ? "is-done" : ""} ${active ? "is-active" : ""} ${warning ? "has-warning" : ""}`} aria-current={active ? "step" : undefined}>
                <span className="scan-stage-track"><motion.span initial={false} animate={{ scaleX: done ? 1 : active ? 0.35 : 0 }} transition={{ duration: reduceMotion ? 0 : 0.6 }} /></span>
                <span className="scan-stage-label"><span>{done ? (warning ? "!" : "✓") : `0${index + 1}`} <span>{stage.name}</span></span><span>{done ? warning ? "Needs Java" : "Detected" : active ? "Scanning" : "Up next"}</span></span>
              </li>;
            })}
          </ol>

          <div className="scan-results" aria-label="Detected system specifications">
            {stages.map((stage, index) => {
              const revealed = revealedCount > index && !!systemInfo;
              return <div key={stage.name} className={`scan-result-slot ${revealed ? "is-revealed" : ""}`}>
                <AnimatePresence mode="wait">
                  {revealed && systemInfo ? <motion.article key="result" className={`scan-result ${activeStage === index ? "just-detected" : ""}`} initial={{ opacity: 0, y: reduceMotion ? 0 : 18, filter: reduceMotion ? "none" : "blur(4px)" }} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }} transition={{ duration: reduceMotion ? 0 : 0.55, ease: [0.22, 1, 0.36, 1] }}>
                    <div className="scan-result-header"><span><ScanIcon kind={index} />{index === 0 ? "Processor" : index === 3 ? "Java runtime" : stage.name}</span><span className={index === 3 && !java?.installed ? "scan-warning-text" : "scan-detected-mark"}>{index === 3 && !java?.installed ? "ACTION NEEDED" : "DETECTED"}</span></div>
                    {index === 0 && <><h2 className="scan-cpu-name">{systemInfo.cpu.model}</h2><div className="scan-facts"><span><strong>{systemInfo.cpu.cores}</strong> cores</span><span><strong>{systemInfo.cpu.threads}</strong> threads</span><span>{systemInfo.arch}</span></div></>}
                    {index === 1 && <><h2 className="scan-big-value">{systemInfo.memory.totalGB}<span>GB RAM</span></h2><div className="scan-stat-row"><span><strong>{systemInfo.memory.freeGB} GB</strong> available</span><span>{systemInfo.memory.usedGB} GB in use</span></div><UsageBar used={systemInfo.memory.usedGB} total={systemInfo.memory.totalGB} label="Memory in use" animate={!reduceMotion} /></>}
                    {index === 2 && (systemInfo.drives.length ? <div className="scan-drives custom-scrollbar">{systemInfo.drives.map((drive, driveIndex) => <div className="scan-drive" key={`${drive.letter}-${driveIndex}`}><div className="scan-stat-row"><strong title={drive.label}>{drive.letter} {drive.label !== drive.letter ? drive.label : "Local drive"}</strong><span>{drive.totalGB} GB</span></div><UsageBar used={drive.usedGB} total={drive.totalGB} label={`${drive.letter} storage in use`} animate={!reduceMotion} /><div className="scan-drive-free">{drive.freeGB} GB available</div></div>)}</div> : <p className="scan-empty-note">No local drives reported. You can choose a storage folder in the next step.</p>)}
                    {index === 3 && (java?.installed ? <><h2 className="scan-big-value"><span className="scan-java-check">✓</span> Java <span>{java.version || "Installed"}</span></h2><p className="scan-empty-note">Runtime found. The Java version needed depends on your Minecraft version.</p></> : <><h2 className="scan-cpu-name">{javaError ? "Couldn’t check Java" : "Java isn’t installed yet"}</h2><p className="scan-empty-note">Minecraft needs Java to start a server.</p><div className="scan-java-actions"><button className="scan-small-button" onClick={() => window.open("https://adoptium.net/", "_blank", "noopener,noreferrer")}>Get Java ↗</button><button className="scan-small-button" onClick={() => void recheckJava()} disabled={rechecking}>{rechecking ? "Checking…" : "Check again"}</button></div></>)}
                  </motion.article> : <motion.div key="placeholder" className="scan-placeholder" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: reduceMotion ? 0 : 0.15 }} aria-hidden="true"><ScanIcon kind={index} /><span>{index === 0 ? "Your processor" : index === 1 ? "Your memory" : index === 2 ? "Your storage" : "Java runtime"}</span><span className="scan-placeholder-line" /></motion.div>}
                </AnimatePresence>
              </div>;
            })}
          </div>
        </div>

        <footer className="scan-footer">
          <span role="status" className={ready ? "scan-ready" : ""}><span className="scan-status-dot" />{error ? "Scan paused" : complete ? ready ? "All checks complete" : "Java needs your attention" : `${revealedCount} of 4 checks complete`}</span>
          <div className="scan-footer-actions">
            {complete && <button className="scan-replay" onClick={() => { setRevealedCount(0); setActiveStage(0); }}>Replay scan</button>}
            {error ? <button className="scan-continue" onClick={retry}>Try again <span aria-hidden="true">↻</span></button> : <button className="scan-continue" disabled={!ready} onClick={onNext}>Continue <span aria-hidden="true">→</span></button>}
          </div>
        </footer>
      </section>
    </motion.main>
  );
}
