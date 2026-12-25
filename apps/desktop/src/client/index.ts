import type { HeadroomClient } from './client';

export type { HeadroomClient } from './client';

/** Real telemetry inside the desktop app; clearly labelled simulated telemetry in a browser. */
export async function connect(): Promise<HeadroomClient> {
  if ('__TAURI_INTERNALS__' in window) {
    return (await import('./tauri')).tauriClient;
  }
  const { createSimulatedClient, isScenarioName } = await import('../simulation/client');
  const query = new URLSearchParams(window.location.search);
  const requested = query.get('scenario');
  return createSimulatedClient(isScenarioName(requested) ? requested : 'light', {
    isPatchy: query.get('signal') === 'patchy',
  });
}
