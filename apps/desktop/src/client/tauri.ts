import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import type { Overview } from '../contracts';
import type { HeadroomClient } from './client';

export const tauriClient: HeadroomClient = {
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
