import { AnimatePresence, motion, useReducedMotion } from "framer-motion";
import "./SetupProgress.css";

export default function SetupProgress({ status, title = "Bringing your setup to life", startup = false }: { status: string; title?: string; startup?: boolean }) {
  const reduced = useReducedMotion();
  const text = status.toLowerCase();
  const stage = text.includes("opening") ? 3 : text.includes("installing") || text.includes("starting") ? 2 : text.includes("download") || text.includes("port") ? 1 : 0;
  const steps = ["Save preferences", "Prepare server", "Configure server", "Open dashboard"];
  return <section className="setup-progress-card" aria-label={startup ? "Opening Nodexity" : "Finishing setup"}>
    <div className="progress-brand"><span>N</span> NODEXITY</div>
    <div className={`progress-emblem ${reduced ? "" : "progress-emblem-animated"}`}><svg viewBox="0 0 32 32" fill="none" stroke="currentColor" strokeWidth="1.3" aria-hidden="true"><path d="m16 3 12 7v13l-12 7-12-7V10Zm0 14v13M4 10l12 7 12-7M10 6l12 7" /></svg></div>
    <span className="progress-eyebrow">{startup ? "YOUR WORKSPACE" : "THE LAST STEP"}</span>
    <h1>{title}</h1>
    <p className="progress-description">{startup ? "Getting everything ready for you." : "We’re preparing your workspace. Your dashboard will open as soon as it’s ready."}</p>
    <div className="progress-current" role="status" aria-live="polite"><span className="progress-activity" /><AnimatePresence mode="wait" initial={false}><motion.span key={status} initial={{ opacity: 0, y: reduced ? 0 : 5 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: reduced ? 0 : 0.15 }}>{status}</motion.span></AnimatePresence></div>
    {!startup && <ol className="progress-pipeline" aria-label="Setup progress">{steps.map((step, index) => <li className={index < stage ? "is-done" : index === stage ? "is-active" : ""} key={step} aria-current={index === stage ? "step" : undefined}><span>{index < stage ? "✓" : `0${index + 1}`}</span>{step}</li>)}</ol>}
    <p className="progress-footnote">{startup ? "Local-first. Built for your worlds." : "Downloads may take a few minutes. Keep Nodexity open."}</p>
  </section>;
}
