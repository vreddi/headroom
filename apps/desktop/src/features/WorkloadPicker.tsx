import { useEffect, useRef, useState } from 'react';

import type { HeadroomClient } from '../client';
import type { Overview, WorkloadId, WorkloadProfile } from '../contracts';

interface Props {
  client: HeadroomClient;
  overview: Overview;
  onChange: (overview: Overview) => void;
}

export function WorkloadPicker({ client, overview, onChange }: Props) {
  const [profiles, setProfiles] = useState<WorkloadProfile[]>([]);
  // Holds the choice until the core confirms it, so quick successive clicks build on each other.
  const [pending, setPending] = useState<WorkloadId[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const latestRequest = useRef(0);
  const selected = pending ?? overview.activeWorkloads;

  useEffect(() => {
    client.listWorkloadProfiles().then(setProfiles, (reason: unknown) => {
      setError(`The list of activities couldn’t be loaded. ${String(reason)}`);
    });
  }, [client]);

  async function toggle(id: WorkloadId) {
    const next = selected.includes(id) ? selected.filter((w) => w !== id) : [...selected, id];
    const request = ++latestRequest.current;
    setPending(next);
    setError(null);
    try {
      const updated = await client.setActiveWorkloads(next);
      if (request === latestRequest.current && updated) onChange(updated);
    } catch (reason) {
      setError(`Your choice couldn’t be applied. ${String(reason)}`);
    }
    if (request === latestRequest.current) setPending(null);
  }

  return (
    <section className="panel">
      <fieldset className="workloads">
        <legend>
          <h2>What are you using this computer for?</h2>
        </legend>
        <p className="quiet">Choose everything you run at the same time.</p>
        <div className="choices">
          {profiles.map((profile) => (
            <label key={profile.id} className="choice">
              <input
                type="checkbox"
                checked={selected.includes(profile.id)}
                onChange={() => void toggle(profile.id)}
              />
              {profile.name}
            </label>
          ))}
        </div>
      </fieldset>
      {error !== null && <p role="alert">{error}</p>}
      {overview.contention.length > 0 && (
        <ul className="contention" aria-label="Where these compete">
          {overview.contention.map((item) => (
            <li key={item.resource} data-pressure={item.pressure ?? 'unknown'}>
              {item.explanation}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
