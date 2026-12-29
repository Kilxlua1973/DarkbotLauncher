// Neue Versionsnummer an allen Stellen eintragen: node scripts/bump-version.mjs 0.2.0
// (Cargo.toml [workspace.package], apps/launcher/package.json, CHANGELOG-Überschrift)
import { readFileSync, writeFileSync } from 'node:fs';
import { bumpCargo, bumpChangelog, bumpJson, isVersion } from './version.mjs';

const version = process.argv[2];
if (!isVersion(version)) {
  console.error('Bitte eine Version wie 0.2.0 angeben, für eine Vorabversion 0.3.0-1 (nach dem Bindestrich nur eine Zahl).');
  process.exit(1);
}
const date = new Date().toISOString().slice(0, 10);
const edits = [
  ['Cargo.toml', (t) => bumpCargo(t, version)],
  ['apps/launcher/package.json', (t) => bumpJson(t, version)],
  ['CHANGELOG.md', (t) => bumpChangelog(t, version, date)],
];
// First compute everything, then write: never half a version change.
const results = edits.map(([file, fn]) => {
  const before = readFileSync(file, 'utf8');
  return [file, before, fn(before)];
});
for (const [file, before, after] of results) {
  if (after === before) {
    console.error(`Abbruch: ${file} konnte nicht geändert werden. Nichts wurde geschrieben.`);
    process.exit(1);
  }
}
for (const [file, , after] of results) writeFileSync(file, after);
console.log(`Version ${version} eingetragen. Weiter: cargo update -w (aktualisiert Cargo.lock), committen, Tag v${version} – siehe docs/RELEASE.md.`);
