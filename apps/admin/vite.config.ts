import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';

const target = process.env.FUSE_BACKEND || 'http://localhost:3000';
export default defineConfig({
  base: '/admin/',
  plugins: [tailwindcss(), svelte()],
  build: { outDir: 'dist', emptyOutDir: true },
  server: {
    port: 5173,
    proxy: {
      '/api': target,
      '/media': target,
      '/plugin-assets': target,
      '/themes-assets': target,
      '/healthz': target
    }
  }
});
