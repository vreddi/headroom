import { useCallback, useEffect, useState } from 'react';

import type { HeadroomClient } from '../client';
import type { Overview } from '../contracts';

/** Several missed readings in a row, so one slow reading doesn't raise an alarm. */
const STALE_AFTER_MS = 10_000;

export function useOverview(client: HeadroomClient) {
  const [overview, setOverview] = useState<Overview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isStale, setIsStale] = useState(false);
  // Changes with every reading, which restarts the countdown below.
  const [receivedAt, setReceivedAt] = useState(0);

  const receive = useCallback((next: Overview) => {
    setOverview(next);
    setError(null);
    setIsStale(false);
    setReceivedAt(performance.now());
  }, []);

  useEffect(() => {
    let cancelled = false;
    let stop: (() => void) | undefined;

    async function start() {
      // Subscribe first so that no reading falls between the two calls.
      const unsubscribe = await client.onOverview(receive);
      if (cancelled) {
        unsubscribe();
        return;
      }
      stop = unsubscribe;
      const current = await client.getOverview();
      // `cancelled` can change while awaiting, which the type checker can't see.
      // eslint-disable-next-line @typescript-eslint/no-unnecessary-condition
      if (current && !cancelled) receive(current);
    }

    start().catch((reason: unknown) => {
      if (!cancelled) setError(String(reason));
    });
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [client, receive]);

  useEffect(() => {
    const timer = setTimeout(() => {
      setIsStale(true);
    }, STALE_AFTER_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [receivedAt]);

  return { overview, error, isStale, receive };
}
