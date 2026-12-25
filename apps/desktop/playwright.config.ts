import { defineConfig, devices } from '@playwright/test';

const port = Number(process.env.HEADROOM_E2E_PORT ?? 1421);
const isCi = Boolean(process.env.CI);

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: isCi,
  retries: isCi ? 1 : 0,
  reporter: isCi ? [['github'], ['html', { open: 'never' }]] : 'list',
  use: { baseURL: `http://localhost:${port}`, trace: 'on-first-retry' },
  projects: [{ name: 'chromium', use: devices['Desktop Chrome'] }],
  webServer: {
    command: 'pnpm dev',
    env: { HEADROOM_DEV_PORT: String(port) },
    url: `http://localhost:${port}`,
    reuseExistingServer: false,
  },
});
