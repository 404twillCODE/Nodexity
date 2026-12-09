import type { Metadata } from "next";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  title: "Docs",
  description: "How to get Nodexity, build it from source and find your way around the repository.",
};

export default function DocsPage() {
  return (
    <div className="mx-auto w-full max-w-4xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">Docs</h1>
        <p className="mt-4 text-xl text-text-secondary">Most people only need to download the app. These notes are for building it.</p>
      </Reveal>

      <Reveal variant="slide">
        <section className="mt-14">
          <h2 className="text-2xl font-extrabold text-white">Use it</h2>
          <p className="mt-3 text-lg text-text-secondary">Download the Server Manager from the <a href="/download" className="text-accent hover:underline">download page</a>, then open it. Nothing else to install.</p>
        </section>
      </Reveal>

      <Reveal variant="unfold">
        <section className="mt-14">
          <h2 className="text-2xl font-extrabold text-white">Build it from source</h2>
          <p className="mt-3 text-text-secondary">You need Rust, Java for the servers, and the trunk tool. Linux and macOS also need the tools listed in the repository.</p>
          <pre className="mt-5 overflow-x-auto rounded-2xl border border-white/10 bg-[#0a0c10] p-5 text-sm leading-relaxed text-text-primary">{`git clone https://github.com/404twillCODE/Nodexity.git
cd Nodexity
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.21.14
cd rust/ui && trunk build --release && cd ..
cargo run --release --features custom-protocol -p nodexity`}</pre>
        </section>
      </Reveal>

      <Reveal variant="rise">
        <section className="mt-14">
          <h2 className="text-2xl font-extrabold text-white">Where things are</h2>
          <ul className="mt-4 space-y-2 text-text-secondary">
            <li><span className="text-text-primary">rust/</span> the Server Manager: core, screens and the app shell</li>
            <li><span className="text-text-primary">App/</span> the launcher and ARK work, in development</li>
            <li><span className="text-text-primary">Website/</span> this site (Next.js)</li>
            <li><span className="text-text-primary">PATCH-NOTES.md</span> every release, in plain words</li>
          </ul>
        </section>
      </Reveal>
    </div>
  );
}
