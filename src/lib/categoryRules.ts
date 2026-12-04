import type { Asset, Category, Kind } from './api';

export function lineScope(kind: Kind, assetId: number | null): 'general' | 'property' {
  return kind === 'expense' && assetId !== null ? 'property' : 'general';
}

export function categoriesForLine(categories: Category[], kind: Kind, assetId: number | null): Category[] {
  const scope = lineScope(kind, assetId);
  return categories.filter((category) => category.kind === kind && !category.archived && category.scope === scope);
}

export function fitsLine(category: Category | undefined, kind: Kind, assetId: number | null): boolean {
  return !category || category.scope === lineScope(kind, assetId);
}

export function isActiveProperty(asset: Asset): boolean {
  return !asset.archived && ['real_estate', 'other'].includes(asset.kind) && asset.role !== 'vehicle';
}
