import { useEffect, useState } from 'react';

import type { HeadroomClient } from '../client';
import type { Component, ComponentKind, History, Metric, Snapshot } from '../contracts';
import { componentsOf, valueOf } from '../lib/snapshot';
import type { LiveFeed } from '../live/feed';
import { LineChart } from './LineChart';
import { LiveChart } from './LiveChart';

const HOUR = 3_600_000;
const RANGES = [
  { label: 'Live', span: null },
  { label: 'Hour', span: HOUR },
  { label: 'Day', span: 24 * HOUR },
  { label: 'Week', span: 7 * 24 * HOUR },
];
/** History gains one point a minute, so asking more often shows nothing new. */
const REFRESH_MS = 60_000;

const CHARTS: { title: string; kind: ComponentKind; metric: Metric }[] = [
  { title: 'Processor in use', kind: 'cpu', metric: 'utilization' },
  { title: 'Memory in use', kind: 'memory', metric: 'used' },
  { title: 'Graphics in use', kind: 'gpu', metric: 'utilization' },
  { title: 'Graphics memory in use', kind: 'gpu', metric: 'used' },
];

interface Props {
  client: HeadroomClient;
  feed: LiveFeed;
  snapshot: Snapshot;
}

export function ActivityCharts({ client, feed, snapshot }: Props) {
  const [span, setSpan] = useState<number | null>(null);

  return (
    <section className="panel" aria-labelledby="activity-heading">
      <div className="activity-header">
        <h2 id="activity-heading">Activity</h2>
        <div role="group" aria-label="Time range" className="ranges">
          {RANGES.map((range) => (
            <button
              key={range.label}
              type="button"
              aria-pressed={span === range.span}
              onClick={() => {
                setSpan(range.span);
              }}
            >
              {range.label}
            </button>
          ))}
        </div>
      </div>
      <div className="charts">
        {CHARTS.map(({ title, kind, metric }) => {
          // The core lists the most capable device of each kind first.
          const component = componentsOf(snapshot, kind)[0];
          const scale = component && scaleOf(snapshot, component, metric);
          return (
            <figure key={title} className="chart">
              <figcaption>{title}</figcaption>
              {!component || scale === undefined ? (
                <p className="empty">
                  {snapshot.gaps.find((gap) => gap.kind === kind && gap.metric === metric)
                    ?.reason ?? 'Headroom doesn’t collect this yet.'}
                </p>
              ) : span === null ? (
                <LiveChart
                  feed={feed}
                  title={title}
                  component={component.id}
                  metric={metric}
                  scale={scale}
                />
              ) : (
                <HistoryChart
                  client={client}
                  title={title}
                  component={component.id}
                  metric={metric}
                  scale={scale}
                  span={span}
                />
              )}
            </figure>
          );
        })}
      </div>
    </section>
  );
}

/** What turns a reading into a percentage, or undefined when it isn't being measured. */
function scaleOf(snapshot: Snapshot, component: Component, metric: Metric): number | undefined {
  if (valueOf(snapshot, component.id, metric) === undefined) return undefined;
  if (metric !== 'used') return 1;
  const capacity = valueOf(snapshot, component.id, 'capacity');
  return capacity ? 100 / capacity : undefined;
}

interface HistoryChartProps {
  client: HeadroomClient;
  title: string;
  component: string;
  metric: Metric;
  scale: number;
  span: number;
}

type State =
  { status: 'loading' } | { status: 'failed' } | { status: 'ready'; history: History | null };

function HistoryChart({ client, title, component, metric, scale, span }: HistoryChartProps) {
  const [state, setState] = useState<State>({ status: 'loading' });

  useEffect(() => {
    let cancelled = false;
    function load() {
      client.getHistory(component, metric, span).then(
        (history) => {
          if (!cancelled) setState({ status: 'ready', history });
        },
        () => {
          if (!cancelled) setState({ status: 'failed' });
        },
      );
    }
    load();
    const timer = setInterval(load, REFRESH_MS);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [client, component, metric, span]);

  if (state.status === 'loading') return <p className="empty" aria-label="Loading" />;
  if (state.status === 'failed') return <p className="empty">This history couldn’t be read.</p>;
  if (!state.history) return <p className="empty">History isn’t being saved.</p>;
  const { history } = state;
  if (history.points.length === 0) {
    return (
      <p className="empty">
        {history.resolution > REFRESH_MS
          ? 'Nothing here yet. This view fills in one hour at a time.'
          : 'Nothing here yet. The first point appears after a minute.'}
      </p>
    );
  }
  // A new key for each range replays the reveal; the minute-by-minute refresh doesn't.
  return (
    <LineChart key={history.to - history.from} title={title} history={history} scale={scale} />
  );
}
