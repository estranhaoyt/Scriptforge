import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Em desenvolvimento a API vem do dev-server Rust; no Tauri é substituída por `invoke`.
export default defineConfig({
  base: './',
  plugins: [svelte()],
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:8787',
      '/asset': 'http://127.0.0.1:8787',
    },
  },
});
