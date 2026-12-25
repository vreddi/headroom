import { useEffect, useRef, useState } from 'react';

import type { HeadroomClient } from './client';
import { ActivityCharts } from './features/ActivityCharts';
import { ComputerDetails } from './features/ComputerDetails';
import { HeadroomSummary } from './features/HeadroomSummary';
import { OtherDimensions } from './features/OtherDimensions';
import { TitleBar } from './features/TitleBar';
import { WorkloadPicker } from './features/WorkloadPicker';
import { useOverview } from './lib/useOverview';
import { LiveFeed } from './live/feed';

export function App({ client }: { client: HeadroomClient }) {
  const { overview, error, isStale, receive } = useOverview(client);
  const [feed] = useState(() => new LiveFeed());
  const mainRef = useRef<HTMLElement>(null);

  // The page scrolls inside <main>, so the arrow and Page keys need focus there to work at once.
  useEffect(() => {
    mainRef.current?.focus({ preventScroll: true });
  }, []);

  useEffect(() => {
    if (overview) feed.push(overview.snapshot);
  }, [feed, overview]);

  return (
    <>
      <TitleBar frame={client.frame} />
      {client.simulated && (
        <aside className="simulated" aria-label="Simulated readings">
          Simulated readings. Open the desktop app to see this computer.
        </aside>
      )}
      <main ref={mainRef} tabIndex={-1}>
        {error !== null ? (
          <p className="panel" role="alert">
            Headroom couldn’t start reading this computer. {error}
          </p>
        ) : overview === null ? (
          <p className="panel" role="status">
            {isStale
              ? 'No readings have arrived. Try restarting Headroom.'
              : 'Taking the first reading…'}
          </p>
        ) : (
          <>
            {isStale && (
              <p className="notice" role="alert">
                Readings have stopped, so everything below is out of date. Try restarting Headroom.
              </p>
            )}
            {overview.historyError !== null && (
              <p className="notice" role="alert">
                History isn’t being saved. {overview.historyError}
              </p>
            )}
            <HeadroomSummary overview={overview} />
            <WorkloadPicker client={client} overview={overview} onChange={receive} />
            <ActivityCharts client={client} feed={feed} snapshot={overview.snapshot} />
            <OtherDimensions assessments={overview.assessments} />
            <ComputerDetails feed={feed} snapshot={overview.snapshot} />
          </>
        )}
      </main>
    </>
  );
}
