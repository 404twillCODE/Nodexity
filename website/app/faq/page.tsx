import type { Metadata } from "next";
import Reveal from "@/components/Reveal";

export const metadata: Metadata = {
  alternates: { canonical: "/faq" },
  title: "FAQ",
  description: "Short answers about the Nodexity Server Manager: cost, data, systems, Java, friends joining and licences.",
};

const faq = [
  { q: "What is Nodexity?", a: "A Minecraft toolkit. The Server Manager is available now. A launcher and an ARK server manager are in development." },
  { q: "Is it free?", a: "Yes. Download it and use it." },
  { q: "Do I need an account?", a: "No. There is no account system." },
  { q: "Where is my data?", a: "On your computer: servers, worlds and settings. Nodexity goes online only for things you ask for, such as downloading server files or plugins." },
  { q: "Which systems?", a: "Windows and Linux are tested by us. macOS 13 or newer is built and click-tested on GitHub's Macs, but not yet checked by hand." },
  { q: "Do I need Java?", a: "Yes, to run Minecraft servers. Nodexity finds the Java you have and tells you if it is missing." },
  { q: "How do friends join?", a: "Use a tunnel. The app has guides for playit.gg, Cloudflare Tunnel and ngrok. Each one says what it needs." },
  { q: "Is it finished?", a: "No. It is early access. Each release is listed in the patch notes." },
  { q: "Is it open source?", a: "The app is AGPL-3.0 and this website is MIT." },
  { q: "Where do I report a problem?", a: "On GitHub, in issues. Say which system and version you have." },
];

export default function FaqPage() {
  return (
    <div className="mx-auto w-full max-w-4xl px-6 pb-28 pt-16">
      <Reveal variant="rise">
        <h1 className="text-5xl font-extrabold tracking-[-0.045em] text-white sm:text-7xl">FAQ</h1>
      </Reveal>
      <div className="mt-12 divide-y divide-white/10">
        {faq.map((item, i) => (
          <Reveal key={item.q} variant={i % 2 ? "slide" : "rise"}>
            <div className="py-7">
              <h2 className="text-xl font-bold text-white">{item.q}</h2>
              <p className="mt-2 text-lg leading-relaxed text-text-secondary">{item.a}</p>
            </div>
          </Reveal>
        ))}
      </div>
    </div>
  );
}
