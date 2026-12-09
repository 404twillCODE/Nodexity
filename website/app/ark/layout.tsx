import type { Metadata } from "next";

export const metadata: Metadata = {
  alternates: { canonical: "/ark" },
  title: "ARK server manager (in development)",
  description: "The Nodexity ARK: Survival server manager. In development.",
};

export default function ArkLayout({ children }: { children: React.ReactNode }) {
  return children;
}
