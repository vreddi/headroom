import type { ComponentId, Snapshot } from '../contracts';
import { formatBytes, formatPercent, formatTemperature } from '../lib/format';
import { componentsOf, valueOf } from '../lib/snapshot';
import type { LiveFeed } from '../live/feed';
import { ThreadBars } from './ThreadBars';

export function ComputerDetails({ feed, snapshot }: { feed: LiveFeed; snapshot: Snapshot }) {
  const cores = componentsOf(snapshot, 'cpuCore').map((core) => ({
    ...core,
    use: valueOf(snapshot, core.id, 'utilization') ?? 0,
  }));
  const busiest = Math.max(0, ...cores.map((core) => core.use));

  return (
    <section className="panel" aria-labelledby="details-heading">
      <h2 id="details-heading">This computer</h2>
      <dl className="details">
        {componentsOf(snapshot, 'cpu').map((cpu) => {
          const use = valueOf(snapshot, cpu.id, 'utilization');
          return (
            <div key={cpu.id}>
              <dt>{cpu.name}</dt>
              <dd>
                {use === undefined ? 'Not measured' : `${formatPercent(use)} in use`}
                {cores.length > 0 && (
                  <>
                    <ThreadBars feed={feed} threads={cores.map((core) => core.id)} />
                    <span className="quiet">
                      {cores.length} threads, busiest at {formatPercent(busiest)}
                    </span>
                  </>
                )}
              </dd>
            </div>
          );
        })}
        {componentsOf(snapshot, 'gpu').map((gpu) => (
          <div key={gpu.id}>
            <dt>{gpu.name}</dt>
            <dd>{describeGraphics(snapshot, gpu.id)}</dd>
          </div>
        ))}
        {[...componentsOf(snapshot, 'memory'), ...componentsOf(snapshot, 'storage')].map((item) => {
          const used = valueOf(snapshot, item.id, 'used');
          const capacity = valueOf(snapshot, item.id, 'capacity');
          return (
            <div key={item.id}>
              <dt>{item.kind === 'storage' ? `Drive ${item.name}` : item.name}</dt>
              <dd>
                {used === undefined || capacity === undefined
                  ? 'Not measured'
                  : `${formatBytes(used)} of ${formatBytes(capacity)} in use`}
              </dd>
            </div>
          );
        })}
      </dl>
    </section>
  );
}

function describeGraphics(snapshot: Snapshot, id: ComponentId): string {
  const use = valueOf(snapshot, id, 'utilization');
  const used = valueOf(snapshot, id, 'used');
  const capacity = valueOf(snapshot, id, 'capacity');
  const temperature = valueOf(snapshot, id, 'temperature');
  const parts = [
    use !== undefined && `${formatPercent(use)} in use`,
    used !== undefined &&
      capacity !== undefined &&
      `${formatBytes(used)} of ${formatBytes(capacity)} memory in use`,
    temperature !== undefined && formatTemperature(temperature),
  ].filter((part) => part !== false);
  return parts.length > 0 ? parts.join(', ') : 'Not measured';
}
