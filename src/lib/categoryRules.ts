import type { Asset, Category, Kind } from './api';

export type LineScope = 'general' | 'property' | 'vehicle';

const noVehicles: ReadonlySet<number> = new Set();

export function lineScope(kind: Kind, assetId: number | null, vehicleIds: ReadonlySet<number> = noVehicles): LineScope {
  if (kind !== 'expense' || assetId === null) return 'general';
  return vehicleIds.has(assetId) ? 'vehicle' : 'property';
}

export function categoriesForLine(categories: Category[], kind: Kind, assetId: number | null, vehicleIds: ReadonlySet<number> = noVehicles): Category[] {
  const scope = lineScope(kind, assetId, vehicleIds);
  return categories.filter((category) => category.kind === kind && !category.archived && category.scope === scope);
}

export function fitsLine(category: Category | undefined, kind: Kind, assetId: number | null, vehicleIds: ReadonlySet<number> = noVehicles): boolean {
  return !category || category.scope === lineScope(kind, assetId, vehicleIds);
}

export function isVehicle(asset: Asset): boolean {
  return asset.kind === 'vehicle' && asset.role === 'vehicle';
}

export function vehicleIdsOf(assets: Asset[]): Set<number> {
  return new Set(assets.filter(isVehicle).map((asset) => asset.id));
}

export function isActiveProperty(asset: Asset): boolean {
  return !asset.archived && ['real_estate', 'other'].includes(asset.kind) && asset.role !== 'vehicle';
}

export function isActiveVehicle(asset: Asset): boolean {
  return !asset.archived && isVehicle(asset);
}
