// Public files (logo, art, icons) live at the site root; on GitHub Pages the base path is added.
export function assetPath(path: string): string {
  return `${process.env.__NEXT_ROUTER_BASEPATH || ""}${path}`;
}
