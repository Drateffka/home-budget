import { check, type Update } from '@tauri-apps/plugin-updater';
import { api } from './api';

export const updates = $state({
  offer: null as Update | null,
  installing: false,
  progress: null as number | null,
  failed: false,
});

export async function checkAtStart() {
  try {
    if (!(await api.updatesAllowed())) return;
    const update = await check();
    if (update) offer(update);
  } catch (e) {
    console.warn('update check failed', e);
  }
}

export async function checkNow(): Promise<'latest' | 'found'> {
  const update = await check();
  if (!update) return 'latest';
  offer(update);
  return 'found';
}

function offer(update: Update) {
  updates.offer = update;
  updates.failed = false;
  updates.progress = null;
}

export function later() {
  if (updates.installing) return;
  updates.offer = null;
  updates.failed = false;
}

export async function installUpdate() {
  const update = updates.offer;
  if (!update || updates.installing) return;
  updates.installing = true;
  updates.failed = false;
  updates.progress = null;
  let total = 0;
  let received = 0;
  try {
    await update.downloadAndInstall((event) => {
      if (event.event === 'Started') total = event.data.contentLength ?? 0;
      if (event.event === 'Progress') {
        received += event.data.chunkLength;
        updates.progress = total > 0 ? Math.min(100, Math.round((received / total) * 100)) : null;
      }
      if (event.event === 'Finished') updates.progress = 100;
    });
    await api.restartApp();
  } catch (e) {
    console.warn('update install failed', e);
    updates.failed = true;
    updates.installing = false;
  }
}
