import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'path';

export default defineConfig({
  plugins: [react()],
  base: './',
  server: {
    port: 3000,
  },
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  build: {
    outDir: 'dist',
  },
  test: {
    include: ['src/**/*.test.{ts,tsx}', 'electron/**/*.test.{mjs,js}', 'selftest/**/*.test.mjs'],
  },
});

