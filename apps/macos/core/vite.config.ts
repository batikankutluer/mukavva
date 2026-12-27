import { defineConfig } from 'vite';

/** Bundles the shared TypeScript for the QuickJS engine inside the macOS app. */
export default defineConfig({
  root: import.meta.dirname,
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    target: 'es2020',
    minify: false,
    lib: { entry: 'entry.ts', formats: ['iife'], name: 'bundle', fileName: () => 'core.js' },
  },
});
