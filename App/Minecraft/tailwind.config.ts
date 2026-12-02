import type { Config } from "tailwindcss";

const config: Config = {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  theme: {
    extend: {
      colors: {
        background: {
          DEFAULT: "#0a0a0a",
          secondary: "#111111",
        },
        accent: {
          DEFAULT: "#2EF2A2",
          hover: "#26D98F",
        },
        text: {
          primary: "#ffffff",
          secondary: "#a0a0a0",
          muted: "#777777",
        },
        border: {
          DEFAULT: "#252525",
          hover: "#3a3a3a",
        },
        minecraft: {
          stone: "#8B8B8B",
          grass: "#7CB342",
          dirt: "#8B6F47",
          wood: "#8B4513",
        },
      },
      fontFamily: {
        sans: ["var(--font-inter)", "system-ui", "sans-serif"],
        mono: ["ui-monospace", "SFMono-Regular", "Menlo", "Monaco", "Consolas", "monospace"],
      },
    },
  },
  plugins: [],
};
export default config;

