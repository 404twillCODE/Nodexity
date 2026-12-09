import type { Metadata } from "next";
import { Inter } from "next/font/google";
import "./globals.css";
import { SystemTopBar, SystemFooter } from "@/components/SystemFrame";
import { WebsiteSettingsProvider } from "@/components/WebsiteSettingsProvider";
import { BootCompleteProvider } from "@/components/BootCompleteContext";
import Scene from "@/components/Scene";
import MotionFx from "@/components/MotionFx";
import PageIntro from "@/components/PageIntro";

const inter = Inter({
  subsets: ["latin"],
  variable: "--font-inter",
  display: "swap",
});

const SITE_URL = "https://nodexity.com";
const SITE_DESCRIPTION =
  "A local-first Minecraft toolkit: the Server Manager, a launcher and an ARK server manager. Your worlds and data stay on your machine.";

export const metadata: Metadata = {
  alternates: { canonical: "/" },
  title: {
    default: "Nodexity",
    template: "%s | Nodexity",
  },
  description: SITE_DESCRIPTION,
  metadataBase: new URL(SITE_URL),
  openGraph: {
    type: "website",
    locale: "en_US",
    url: SITE_URL,
    siteName: "Nodexity",
    title: "Nodexity",
    description: SITE_DESCRIPTION,
  },
  twitter: {
    card: "summary",
    title: "Nodexity",
    description: SITE_DESCRIPTION,
  },
  icons: {
    icon: [
      { url: "/favicon.ico", sizes: "any" },
      { url: "/icon-256.png", type: "image/png", sizes: "256x256" },
    ],
    apple: "/icon-256.png",
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en" className={inter.variable}>
      <body className="flex h-full flex-col overflow-hidden">
        {/* Skip-to-content link for keyboard / screen-reader users */}
        <a
          href="#main-content"
          className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-[100] focus:rounded focus:rounded-pill focus:bg-accent focus:px-4 focus:py-2 focus:text-sm focus:text-background focus:outline-none"
        >
          Skip to content
        </a>
        <Scene />
        <MotionFx />
        <WebsiteSettingsProvider>
          <BootCompleteProvider>
            <div className="relative z-10 flex min-h-0 flex-1 flex-col overflow-y-auto overflow-x-hidden">
              <SystemTopBar />
              <main id="main-content" className="relative z-10 flex flex-1 flex-col">
                  <PageIntro>{children}</PageIntro>
              </main>
              <SystemFooter />
            </div>
          </BootCompleteProvider>
        </WebsiteSettingsProvider>
      </body>
    </html>
  );
}
