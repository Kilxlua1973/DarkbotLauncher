// Pure helpers for bump-version.mjs and release.mjs (tested in version.test.mjs).
const CARGO = /(\[workspace\.package\][^[]*?\nversion = ")([^"]+)(")/;
export const cargoVersion = (text) => CARGO.exec(text)?.[2];
export function bumpCargo(text, v) {
  return text.replace(CARGO, `$1${v}$3`);
}
export function bumpJson(text, v) {
  return text.replace(/("version":\s*")[^"]+(")/, `$1${v}$2`);
}
export function bumpChangelog(text, v, date) {
  return text.replace('## Unveröffentlicht\n', `## Unveröffentlicht\n\n## ${v} – ${date}\n`);
}
/** Everything under `## <v> – <date>`; empty if there is nothing. */
export function changelogSection(text, v) {
  const [, ...sections] = `\n${text}`.split('\n## ');
  const own = sections.find((s) => s.split('\n', 1)[0].split(' ')[0] === v) ?? '';
  return own.slice(own.split('\n', 1)[0].length).trim();
}
// After the hyphen only a number: the Windows .msi format allows nothing else.
export const isVersion = (v) => /^\d+\.\d+\.\d+(-\d{1,4})?$/.test(v ?? '');
