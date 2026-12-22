const dashes = ['', '7 4', '2 3', '9 3 2 3', '', '7 4'];
const shapes = ['circle', 'square', 'triangle', 'diamond', 'ring', 'box'];

export type SeriesStyle = { color: string; dash: string; shape: string };

export function seriesStyle(rank: number): SeriesStyle {
  const slot = rank % 6;
  const variant = (slot + Math.floor(rank / 6)) % 6;
  return { color: `var(--series-${slot + 1})`, dash: dashes[variant], shape: shapes[variant] };
}

export function marker(shape: string, cx: number, cy: number) {
  const r = 4.5;
  if (shape === 'square' || shape === 'box') return `M ${cx - r} ${cy - r} h ${2 * r} v ${2 * r} h ${-2 * r} Z`;
  if (shape === 'triangle') return `M ${cx} ${cy - r - 1} L ${cx + r + 1} ${cy + r} L ${cx - r - 1} ${cy + r} Z`;
  if (shape === 'diamond') return `M ${cx} ${cy - r - 1} L ${cx + r + 1} ${cy} L ${cx} ${cy + r + 1} L ${cx - r - 1} ${cy} Z`;
  return `M ${cx - r} ${cy} a ${r} ${r} 0 1 0 ${2 * r} 0 a ${r} ${r} 0 1 0 ${-2 * r} 0`;
}

export function hollow(shape: string) {
  return shape === 'ring' || shape === 'box';
}

export function niceTicks(values: number[]): number[] {
  const max = Math.max(0, ...values);
  const min = Math.min(0, ...values);
  const raw = Math.max(max - min, 100) / 4;
  const power = 10 ** Math.floor(Math.log10(raw));
  const fraction = raw / power;
  const step = (fraction <= 1 ? 1 : fraction <= 2 ? 2 : fraction <= 5 ? 5 : 10) * power;
  const low = Math.floor(min / step) * step;
  const high = Math.max(low + 4 * step, Math.ceil(max / step) * step);
  return Array.from({ length: Math.round((high - low) / step) + 1 }, (_, i) => low + i * step);
}
