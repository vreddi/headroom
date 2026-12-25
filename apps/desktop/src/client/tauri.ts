import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';

import type { Overview } from '../contracts';
import type { HeadroomClient, WindowFrame } from './client';

/** The window's own configuration decides who draws the title bar. See docs/adr/0007. */
export async function connectToCore(): Promise<HeadroomClient> {
  const isDecorated = await getCurrentWindow().isDecorated();
  return { ...core, frame: isDecorated ? null : frame };
}

const core: Omit<HeadroomClient, 'frame'> = {
  simulated: false,
  getOverview: () => invoke('get_overview'),
  getHistory: (component, metric, spanMs) => invoke('get_history', { component, metric, spanMs }),
  listWorkloadProfiles: () => invoke('list_workload_profiles'),
  setActiveWorkloads: (workloads) => invoke('set_active_workloads', { workloads }),
  onOverview: (listener) =>
    listen<Overview>('overview', (event) => {
      listener(event.payload);
    }),
};

const frame: WindowFrame = {
  minimize: () => getCurrentWindow().minimize(),
  toggleMaximize: () => getCurrentWindow().toggleMaximize(),
  close: () => getCurrentWindow().close(),
  onMaximized: async (listener) => {
    const report = async () => {
      listener(await getCurrentWindow().isMaximized());
    };
    // Snapping, shortcuts and dragging also change this, and each of them resizes the window.
    const stop = await getCurrentWindow().onResized(() => void report());
    await report();
    return stop;
  },
};
