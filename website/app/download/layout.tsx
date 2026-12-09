import type { Metadata } from "next";

export const metadata: Metadata = {
  alternates: { canonical: "/download" },
  title: "Download",
  description:
    "Download the Nodexity Server Manager for Windows, macOS and Linux, with the release notes for your system.",
};

export default function DownloadLayout({ children }: { children: React.ReactNode }) {
  return children;
}
