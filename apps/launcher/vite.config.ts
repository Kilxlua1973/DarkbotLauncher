import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { readFileSync } from 'node:fs';
import { defineConfig } from 'vitest/config';

const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as { version: string };

// Tauri erwartet einen festen Port. Nur auf 127.0.0.1, nie im Netz.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    // Eingebaute Themes liegen im Repo unter resources/ (gemeinsam mit Rust).
    fs: { allow: ['../..'] },
  },
  // Nichts wird als data:-Adresse eingebaut: Schriften dürfen nur aus dem Programm selbst kommen (font-src).
  build: { target: 'es2022', sourcemap: false, assetsInlineLimit: 0 },
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
    testTimeout: 20_000,
    css: false,
  },
});
