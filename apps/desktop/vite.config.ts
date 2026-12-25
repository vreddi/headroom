import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    // Override when another worktree is already using the port. See AGENTS.md.
    port: Number(process.env.HEADROOM_DEV_PORT ?? 1420),
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: {
    // Tauri supplies the webview: Chromium on Windows, WebKit on macOS and Linux.
    target: ['chrome120', 'safari16.4'],
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}'],
    setupFiles: ['src/test-setup.ts'],
  },
});
