const narrow = new Set([' ', '\u00a0', '\u202f', ',', '.']);

function textUnits(text: string): number {
  return [...text].reduce((sum, char) => sum + (narrow.has(char) ? 0.4 : 1), 0);
}

export function figureWidth(texts: string[], padding: number, scale = 1): string {
  const units = Math.max(2, ...texts.map(textUnits)) * scale;
  return `calc(${units.toFixed(1)}ch + ${padding}px)`;
}
