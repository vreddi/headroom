import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, test, vi } from 'vitest';

import { App } from './App';
import type { HeadroomClient } from './client';
import type { Overview, WorkloadId } from './contracts';
import { createSimulatedClient, scenarios } from './simulation/client';

const EMPTY_HISTORY = { from: 0, to: 1, resolution: 60_000, points: [] };

/** The real interface over a client whose behavior a test can replace. */
function clientWith(overrides: Partial<HeadroomClient> = {}): HeadroomClient {
  return { ...createSimulatedClient('light', { intervalMs: 1e9 }), ...overrides };
}

afterEach(() => {
  vi.useRealTimers();
});

test('leads with the conclusion, the score and its confidence', async () => {
  render(<App client={clientWith()} />);
  expect(
    await screen.findByRole('heading', { name: /tightest resource, with \d+% free/ }),
  ).toBeVisible();
  expect(screen.getByText(/Headroom score/)).toHaveTextContent(/of 100, medium confidence/);
});

test('says why a reading is missing and never shows a score for it', async () => {
  render(<App client={createSimulatedClient('unmeasured', { intervalMs: 1e9 })} />);
  expect(await screen.findByText(/depends on your graphics processor/)).toBeVisible();
  expect(screen.queryByText(/Headroom score/)).not.toBeInTheDocument();
});

test('labels simulated readings, and only those', async () => {
  const { unmount } = render(<App client={clientWith()} />);
  expect(await screen.findByRole('complementary')).toHaveTextContent('Simulated readings');
  unmount();
  render(<App client={clientWith({ simulated: false })} />);
  await screen.findByText(/Headroom score/);
  expect(screen.queryByRole('complementary')).not.toBeInTheDocument();
});

test('draws window buttons only when the system draws no title bar', async () => {
  const { unmount } = render(<App client={clientWith()} />);
  expect(await screen.findByRole('heading', { level: 1, name: 'Headroom' })).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Close' })).not.toBeInTheDocument();
  unmount();

  const close = vi.fn(() => Promise.resolve());
  const { frame } = createSimulatedClient('light', { hasFrame: true });
  if (!frame) throw new Error('The simulated client has no frame');
  render(<App client={clientWith({ frame: { ...frame, close } })} />);
  await userEvent.click(screen.getByRole('button', { name: 'Close' }));
  expect(close).toHaveBeenCalledOnce();
});

test('the window can still be closed when the core cannot start', async () => {
  const { frame } = createSimulatedClient('light', { hasFrame: true });
  const getOverview = () => Promise.reject(new Error('no core'));
  render(<App client={clientWith({ frame, getOverview })} />);
  await screen.findByRole('alert');
  expect(screen.getByRole('button', { name: 'Close' })).toBeVisible();
});

test('the maximize button follows the state of the window', async () => {
  const { frame } = createSimulatedClient('light', { hasFrame: true });
  render(<App client={clientWith({ frame })} />);
  await userEvent.click(screen.getByRole('button', { name: 'Maximize' }));
  await userEvent.click(screen.getByRole('button', { name: 'Restore' }));
  expect(screen.getByRole('button', { name: 'Maximize' })).toBeVisible();
});

test('quick successive choices build on each other', async () => {
  const requests: WorkloadId[][] = [];
  const replies: ((overview: Overview) => void)[] = [];
  const client = clientWith({
    setActiveWorkloads: (workloads) => {
      requests.push(workloads);
      return new Promise((resolve) => replies.push(resolve));
    },
  });
  render(<App client={client} />);
  await userEvent.click(await screen.findByRole('checkbox', { name: 'Gaming' }));
  await userEvent.click(screen.getByRole('checkbox', { name: 'Video editing' }));
  expect(requests).toEqual([['gaming'], ['gaming', 'videoEditing']]);

  // The first reply arrives late and must not undo the second choice.
  await act(async () => {
    replies[0]?.({ ...scenarios.light, activeWorkloads: ['gaming'] });
    await Promise.resolve();
  });
  expect(screen.getByRole('checkbox', { name: 'Video editing' })).toBeChecked();
});

test('a rejected choice is undone and explained', async () => {
  const client = clientWith({ setActiveWorkloads: () => Promise.reject(new Error('locked')) });
  render(<App client={client} />);
  const gaming = await screen.findByRole('checkbox', { name: 'Gaming' });
  await userEvent.click(gaming);
  expect(await screen.findByRole('alert')).toHaveTextContent('couldn’t be applied');
  expect(gaming).not.toBeChecked();
});

test('warns when readings stop', async () => {
  vi.useFakeTimers();
  render(<App client={clientWith()} />);
  await act(() => vi.advanceTimersByTimeAsync(5_000));
  expect(screen.queryByText(/Readings have stopped/)).not.toBeInTheDocument();
  await act(() => vi.advanceTimersByTimeAsync(6_000));
  expect(screen.getByText(/Readings have stopped/)).toBeVisible();
});

test('reports a core that cannot start', async () => {
  render(<App client={clientWith({ getOverview: () => Promise.reject(new Error('no core')) })} />);
  expect(await screen.findByRole('alert')).toHaveTextContent('no core');
});

test.each([
  ['empty', () => Promise.resolve(EMPTY_HISTORY), /first point appears after a minute/],
  ['not saved', () => Promise.resolve(null), 'History isn’t being saved.'],
  ['unreadable', () => Promise.reject(new Error('io')), 'This history couldn’t be read.'],
])('explains history that is %s', async (_, getHistory, message) => {
  render(<App client={clientWith({ getHistory })} />);
  await userEvent.click(await screen.findByRole('button', { name: 'Hour' }));
  expect(await screen.findAllByText(message)).toHaveLength(4);
});

test('explains a chart that has nothing to measure', async () => {
  render(<App client={createSimulatedClient('unmeasured', { intervalMs: 1e9 })} />);
  const charts = await screen.findAllByRole('figure');
  const explained = charts.filter((c) =>
    c.textContent.includes('No graphics processor was found.'),
  );
  expect(explained).toHaveLength(2);
});

test('lists the graphics card with its temperature', async () => {
  render(<App client={clientWith()} />);
  expect(await screen.findByText(/of 16\.0 GB memory in use, 48 °C/)).toBeVisible();
});

test('lists what each unscored dimension is waiting for', async () => {
  render(<App client={clientWith()} />);
  const heading = await screen.findByRole('heading', { name: 'Health' });
  const article = heading.closest('article');
  if (!article) throw new Error('Health is not in an article');
  expect(within(article).getByText(/Windows doesn't share processor temperature/)).toBeVisible();
  expect(within(article).getAllByRole('listitem')).toHaveLength(2);
});
