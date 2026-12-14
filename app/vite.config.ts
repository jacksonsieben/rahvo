import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { readFileSync } from 'node:fs';

// In `npm run dev` the API is reached through this proxy, so the page and the
// API share an origin. Set RAHVO_API_URL to point it at another API.
const apiUrl = process.env.RAHVO_API_URL ?? 'http://localhost:8080';

const { version } = JSON.parse(
  readFileSync(new URL('./package.json', import.meta.url), 'utf8'),
) as {
  version: string;
};

export default defineConfig({
  plugins: [svelte()],
  define: { __RAHVO_VERSION__: JSON.stringify(version) },
  // Tauri expects a fixed port and must see Rust errors in the terminal.
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    proxy: { '/health': apiUrl, '/api': apiUrl },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: { target: 'es2022' },
  // Tests mount components, so they need Svelte's browser build.
  ...(process.env.VITEST ? { resolve: { conditions: ['browser'] } } : {}),
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test-setup.ts'],
  },
});
