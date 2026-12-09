import type { Config } from "tailwindcss";

// Colours follow the app's Redesign.css: a dark night ink, one green accent, glass panels.
const config: Config = {
  content: [
    "./pages/**/*.{js,ts,jsx,tsx,mdx}",
    "./components/**/*.{js,ts,jsx,tsx,mdx}",
    "./app/**/*.{js,ts,jsx,tsx,mdx}",
  ],
  theme: {
    extend: {
      colors: {
        background: {
          DEFAULT: "#0b0d11",
          secondary: "#12151a",
        },
        accent: {
          DEFAULT: "#5ee08a",
          hover: "#75e89d",
        },
        text: {
          primary: "#eef2f5",
          secondary: "#a7b0bc",
          muted: "#78828f",
        },
        border: {
          DEFAULT: "#ffffff17",
          hover: "#ffffff33",
        },
        minecraft: {
          stone: "#8B8B8B",
          grass: "#7CB342",
          dirt: "#8B6F47",
          wood: "#8B4513",
        },
      },
      fontFamily: {
        // One typeface, like the app. Code and console text stay readable in Inter too.
        sans: ["var(--font-inter)", "system-ui", "sans-serif"],
        mono: ["var(--font-inter)", "system-ui", "sans-serif"],
      },
      borderRadius: {
        pill: "999px",
      },
    },
  },
  plugins: [],
};
export default config;
