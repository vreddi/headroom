import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

test('explains competition between workloads that run together', async ({ page }) => {
  await page.goto('/?scenario=contended');
  await expect(page.getByRole('heading', { level: 2 }).first()).toHaveText(/close to the limit/);
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(2);
  await expect(
    page.getByRole('list', { name: 'Where these compete' }).getByRole('listitem'),
  ).toHaveText([/compete for the processor/, /compete for memory/]);
});

test('shows how the score was worked out', async ({ page }) => {
  await page.goto('/');
  await page.getByText('How this is worked out').click();
  await expect(page.getByRole('row', { name: /Memory/ })).toBeVisible();
  await expect(page.getByText('Method headroom/0.2')).toBeVisible();
});

test('gives no score before there are enough readings', async ({ page }) => {
  await page.goto('/?scenario=starting');
  await expect(page.getByText(/Taking the first readings/)).toBeVisible();
  await expect(page.getByText('Headroom score')).toHaveCount(0);
});

test('activities can be chosen with the keyboard', async ({ page }) => {
  await page.goto('/');
  const gaming = page.getByRole('checkbox', { name: 'Gaming' });
  await gaming.focus();
  await page.keyboard.press('Space');
  await expect(gaming).toBeChecked();
});

test('the page scrolls from the keyboard while the title bar stays in place', async ({ page }) => {
  await page.goto('/?frame=windows');
  await expect(page.getByRole('heading', { name: 'This computer', exact: true })).toBeAttached();
  await page.keyboard.press('End');
  await expect(page.getByRole('heading', { name: 'This computer', exact: true })).toBeInViewport();
  await expect(page.getByRole('button', { name: 'Close' })).toBeInViewport();
});

test('history shows a value under the pointer', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Week' }).click();
  await page.getByRole('img', { name: /^Memory in use/ }).hover();
  await expect(page.locator('.tooltip')).toHaveText(/\d+%/);
});

/** Counts how many different pictures the first live chart shows over a number of frames. */
async function countPictures(page: Page, frames: number): Promise<number> {
  return page
    .locator('.chart canvas')
    .first()
    .evaluate(
      (canvas: HTMLCanvasElement, total) =>
        new Promise<number>((resolve) => {
          const pictures = new Set<string>();
          let seen = 0;
          const step = () => {
            pictures.add(canvas.toDataURL());
            seen += 1;
            if (seen < total) requestAnimationFrame(step);
            else resolve(pictures.size);
          };
          requestAnimationFrame(step);
        }),
      frames,
    );
}

test('live charts move on every frame, not on every reading', async ({ page }) => {
  await page.goto('/');
  await page.locator('.chart canvas').first().scrollIntoViewIfNeeded();
  await expect(page.locator('.live-value').first()).toHaveText(/\d+%/, { timeout: 8_000 });
  expect(await countPictures(page, 60)).toBeGreaterThan(50);
});

test('live charts hold still between readings when motion is unwelcome', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');
  await page.locator('.chart canvas').first().scrollIntoViewIfNeeded();
  await expect(page.locator('.live-value').first()).toHaveText(/\d+%/, { timeout: 8_000 });
  expect(await countPictures(page, 60)).toBeLessThan(5);
});

for (const colorScheme of ['light', 'dark'] as const) {
  for (const scenario of ['light', 'contended', 'unmeasured', 'starting']) {
    test(`${scenario} is accessible in ${colorScheme} mode and fits a narrow window`, async ({
      page,
    }) => {
      await page.emulateMedia({ colorScheme, reducedMotion: 'reduce' });
      await page.setViewportSize({ width: 480, height: 800 });
      await page.goto(`/?scenario=${scenario}&frame=windows`);
      await expect(page.getByRole('heading', { name: 'This computer', exact: true })).toBeVisible();
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(violations).toEqual([]);
      const overflow = await page.evaluate(() =>
        [document.documentElement, ...document.querySelectorAll('main')].map(
          (element) => element.scrollWidth - element.clientWidth,
        ),
      );
      expect(overflow).toEqual([0, 0]);
    });
  }
}
