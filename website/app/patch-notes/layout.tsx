import type { Metadata } from "next";

export const metadata: Metadata = {
  title: "Patch notes",
  description: "Every Nodexity Server Manager release, newest first, in plain words.",
};

export default function ChangelogLayout({ children }: { children: React.ReactNode }) {
  return children;
}
