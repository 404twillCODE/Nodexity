module.exports = {
  content: ["./index.html", "./src/**/*.rs", "../../minecraft-launcher/screens/**/*.rs", "../../ark-server/screens/**/*.rs"],
  theme: {
    extend: {
      colors: {
        background: { DEFAULT: "#0b0d11", secondary: "#13161b" },
        accent: { DEFAULT: "#5ee08a", hover: "#4bcc77" },
        text: { primary: "#ffffff", secondary: "#a7b0bc", muted: "#78828f" },
        border: { DEFAULT: "#242932", hover: "#394150" },
        minecraft: { stone: "#8B8B8B", grass: "#7CB342", dirt: "#8B6F47", wood: "#8B4513" },
      },
      fontFamily: {
        sans: ["var(--font-inter)", "system-ui", "sans-serif"],
        mono: ["ui-monospace", "SFMono-Regular", "Menlo", "Monaco", "Consolas", "monospace"],
      },
    },
  },
  plugins: [],
};
