import Link from "next/link";
import type { ReactNode } from "react";

// A page for a part of Nodexity that is still being built. It says so plainly and lists only what
// is planned. The ARK part wears its own look (the Scene picks the world from the path).
export default function PartPage({
  eyebrow,
  title,
  lead,
  planned,
  note,
  tone = "minecraft",
  demo,
}: {
  eyebrow: string;
  title: string;
  lead: string;
  planned: { title: string; text: string }[];
  note: string;
  tone?: "minecraft" | "ark";
  demo?: ReactNode;
}) {
  const accent = tone === "ark" ? "text-[#ffb347]" : "text-accent";
  return (
    <div className="mx-auto w-full max-w-5xl px-6 pb-24 pt-16">
      <p className={`rise text-xs font-semibold tracking-wide ${accent}`}>{eyebrow}</p>
      <h1 className="rise mt-3 text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">{title}</h1>
      <span className="rise mt-5 inline-flex items-center gap-2 rounded-pill border border-[#ffc14d66] bg-[#ffc14d14] px-4 py-1.5 text-sm font-semibold text-[#ffc14d]">
        <i className="h-2 w-2 rounded-full bg-[#ffc14d]" aria-hidden />
        In development. Not released yet.
      </span>
      <p className="rise mt-6 max-w-2xl text-lg leading-relaxed text-text-secondary">{lead}</p>

      {demo && <div className="reveal reveal-pop is-in mt-12">{demo}</div>}

      <h2 className="mt-16 text-2xl font-extrabold tracking-tight text-white">Planned</h2>
      <div className="mt-6 grid gap-3 sm:grid-cols-2">
        {planned.map((p, i) => (
          <div key={p.title} className="reveal reveal-rise" style={{ transitionDelay: `${i * 80}ms` }}>
            <article data-tilt="4" className="system-card h-full p-5">
              <h3 className="font-semibold text-white">{p.title}</h3>
              <p className="mt-1.5 text-sm leading-relaxed text-text-secondary">{p.text}</p>
            </article>
          </div>
        ))}
      </div>

      <p className="mt-12 max-w-2xl text-sm leading-relaxed text-text-muted">{note}</p>
      <p className="mt-6 text-sm text-text-muted">
        Available now: <Link href="/download" className="text-accent hover:underline">the Server Manager</Link>.
        See <Link href="/features" className="text-accent hover:underline">its features</Link>.
      </p>
    </div>
  );
}
