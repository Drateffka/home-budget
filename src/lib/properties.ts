import type { Asset } from './api';
import { t } from './i18n/index.svelte';

export function filterProperties(assets: Asset[]): Asset[] {
  return assets
    .filter((a) => ['real_estate', 'other'].includes(a.kind) && a.role !== 'vehicle')
    .sort((a, b) => Number(a.archived) - Number(b.archived) || a.name.localeCompare(b.name));
}

export function filterVehicles(assets: Asset[]): Asset[] {
  return assets.filter((a) => a.role === 'vehicle').sort((a, b) => Number(a.archived) - Number(b.archived) || a.name.localeCompare(b.name));
}

export function filterInvestments(assets: Asset[]): Asset[] {
  return assets.filter((a) => a.kind === 'securities').sort((a, b) => Number(a.archived) - Number(b.archived) || a.name.localeCompare(b.name));
}

export function propertyLabel(property: Asset): string {
  return property.archived ? t(property.disposal === 'sold' ? 'tx.asset_sold' : 'tx.asset_handed_over', { name: property.name }) : property.name;
}
