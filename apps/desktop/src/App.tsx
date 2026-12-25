import { useEffect, useState } from 'react';

import type { HeadroomClient } from './client';
import { ActivityCharts } from './features/ActivityCharts';
import { ComputerDetails } from './features/ComputerDetails';
import { HeadroomSummary } from './features/HeadroomSummary';
import { OtherDimensions } from './features/OtherDimensions';
import { WorkloadPicker } from './features/WorkloadPicker';
import { useOverview } from './lib/useOverview';
import { LiveFeed } from './live/feed';

export function App({ client }: { client: HeadroomClient }) {
  const { overview, error, isStale, receive } = useOverview(client);
  const [feed] = useState(() => new LiveFeed());

  useEffect(() => {
    if (overview) feed.push(overview.snapshot);
  }, [feed, overview]);

  return (
    <>
      {client.simulated && (
        <aside className="simulated" aria-label="Simulated readings">
          Simulated readings. Open the desktop app to see this computer.
        </aside>
      )}
      <main>
        <h1 className="wordmark">Headroom</h1>
        {error !== null ? (
          <p role="alert">Headroom couldn’t start reading this computer. {error}</p>
        ) : overview === null ? (
          <p role="status">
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
