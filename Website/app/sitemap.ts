import type { MetadataRoute } from "next";

const BASE_URL = "https://nodexity.com";

export default function sitemap(): MetadataRoute.Sitemap {
  const routes = [
    "",
    "/patch-notes",
    "/compare",
    "/docs",
    "/donate",
    "/ark",
    "/faq",
    "/features",
    "/launcher",
        "/privacy",
    "/pure",
    "/settings",
    "/download",
    "/status",
    "/support",
    "/terms",
  ];

  return routes.map((route) => ({
    url: `${BASE_URL}${route}`,
    lastModified: new Date(),
    changeFrequency: "weekly" as const,
    priority: route === "" ? 1 : 0.8,
  }));
}
