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

const versionPattern = /^\d+\.\d+\.\d+$/;

function splitLines(text: string) {
  return text.replace(/\r/g, '').split('\n');
}

function isHeader(lines: string[], i: number) {
  return isUnderline(lines[i + 1]) && !isUnderline(lines[i]);
}

function readSection(lines: string[], start: number): ReleaseNotes {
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

export function parseReleaseNotes(text: string, version: string): ReleaseNotes | null {
  const lines = splitLines(text);
  const start = lines.findIndex((line, i) => isHeader(lines, i) && line.split(/\s+/).includes(version));
  return start < 0 ? null : readSection(lines, start);
}

export function parseAllReleaseNotes(text: string): ReleaseNotes[] {
  const lines = splitLines(text);
  return lines.flatMap((line, i) => (isHeader(lines, i) && line.split(/\s+/).some((word) => versionPattern.test(word)) ? [readSection(lines, i)] : []));
}

export function releaseNotes(locale: Locale, version: string) {
  return parseReleaseNotes(sources[locale], version);
}

export function allReleaseNotes(locale: Locale) {
  return parseAllReleaseNotes(sources[locale]);
}
