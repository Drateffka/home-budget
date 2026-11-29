import { readFileSync } from 'node:fs';

const files = { pl: 'src/lib/i18n/pl.json', en: 'src/lib/i18n/en.json' };
const strings = Object.fromEntries(Object.entries(files).map(([language, path]) => [language, JSON.parse(readFileSync(path, 'utf-8'))]));

const onlyIn = (language, other) => Object.keys(strings[language]).filter((key) => !(key in strings[other]));
const placeholders = (text) => [...new Set(String(text).match(/\{[A-Za-z0-9_]+\}/g) ?? [])].sort();

const problems = [];
for (const [language, other] of [['pl', 'en'], ['en', 'pl']]) {
  const keys = onlyIn(language, other);
  if (keys.length) problems.push(`Keys in ${files[language]} missing from ${files[other]}:\n${keys.map((key) => `  ${key}`).join('\n')}`);
}

const mismatched = Object.keys(strings.pl)
  .filter((key) => key in strings.en)
  .map((key) => ({ key, pl: placeholders(strings.pl[key]), en: placeholders(strings.en[key]) }))
  .filter(({ pl, en }) => pl.join() !== en.join());
if (mismatched.length) {
  problems.push(`Keys with different {placeholders}:\n${mismatched.map(({ key, pl, en }) => `  ${key}: pl [${pl.join(', ')}] en [${en.join(', ')}]`).join('\n')}`);
}

if (problems.length) {
  console.error(`i18n key check failed.\n${problems.join('\n')}`);
  process.exit(1);
}
console.log(`i18n key check passed: ${Object.keys(strings.en).length} keys, same keys and placeholders in pl.json and en.json.`);
