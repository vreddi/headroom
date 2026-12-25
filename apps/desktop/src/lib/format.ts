const GIB = 1_073_741_824;

export function formatPercent(value: number): string {
  return `${Math.round(value)}%`;
}

export function formatBytes(bytes: number): string {
  const gib = bytes / GIB;
  if (gib >= 1024) return `${(gib / 1024).toFixed(1)} TB`;
  return `${gib >= 100 ? Math.round(gib) : gib.toFixed(1)} GB`;
}

export function formatTemperature(celsius: number): string {
  return `${Math.round(celsius)} °C`;
}
