import type { Metadata } from "next";

export const metadata: Metadata = {
  alternates: { canonical: "/launcher" },
  title: "Launcher (in development)",
  description: "The Nodexity Minecraft launcher: instances, one-click Play, and mods and modpacks from Modrinth. In development.",
};

export default function LauncherLayout({ children }: { children: React.ReactNode }) {
  return children;
}
