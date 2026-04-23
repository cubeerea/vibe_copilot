import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';

export default defineConfig({
  plugins: [
    svelte({ hot: !process.env.VITEST }),
    // svelteTesting inserts 'browser' before 'node' in resolve.conditions,
    // which makes `import from 'svelte'` resolve to the browser/client entry
    // instead of the server/SSR entry (avoiding lifecycle_function_unavailable).
    svelteTesting(),
  ],
  resolve: {
    // 'node' must be present so svelteTesting() can insert 'browser' before it.
    conditions: ['node'],
  },
  test: {
    environment: 'jsdom',
    globals: true,
    include: ['src/tests/**/*.test.ts'],
    setupFiles: ['@testing-library/svelte/vitest'],
  },
});
