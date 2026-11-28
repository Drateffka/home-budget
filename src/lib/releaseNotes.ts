import historyPl from '../../docs/version-history.txt?raw';
import historyEn from '../../docs/version-history-en.txt?raw';
import type { Locale } from './i18n/index.svelte';

export type NoteItem = { text: string; children: string[] };
export type NoteGroup = { heading: string | null; items: NoteItem[] };
export type ReleaseNotes = { title: string; groups: NoteGroup[] };

const sources: Record<Locale, string> = { pl: historyPl, en: historyEn };

function isUnderline(line: string | undefined) {
  return line !== undefined && /^-{3,}$/.test(line.trim());
}

export function parseReleaseNotes(text: string, version: string): ReleaseNotes | null {
  const lines = text.replace(/\r/g, '').split('\n');
  const start = lines.findIndex((line, i) => isUnderline(lines[i + 1]) && line.split(/\s+/).includes(version));
  if (start < 0) return null;
  const groups: NoteGroup[] = [];
  for (let i = start + 2; i < lines.length && !isUnderline(lines[i + 1]); i++) {
    const line = lines[i];
    const nested = line.match(/^\s+- (.*)$/);
    const top = line.match(/^- (.*)$/);
    if (nested) groups.at(-1)?.items.at(-1)?.children.push(nested[1]);
    else if (top) {
      if (groups.length === 0) groups.push({ heading: null, items: [] });
      groups[groups.length - 1].items.push({ text: top[1], children: [] });
    } else if (line.trim()) groups.push({ heading: line.trim(), items: [] });
  }
  return { title: lines[start].trim(), groups };
}

export function releaseNotes(locale: Locale, version: string) {
  return parseReleaseNotes(sources[locale], version);
}
