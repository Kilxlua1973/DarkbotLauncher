import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { bumpCargo, bumpChangelog, bumpJson, cargoVersion, changelogSection, isVersion } from './version.mjs';

test('Cargo workspace version only', () => {
  const t = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.1.0"\nedition = "2021"\n\n[workspace.dependencies]\nserde = { version = "1" }\n';
  const out = bumpCargo(t, '0.2.0');
  assert.match(out, /\[workspace\.package\]\nversion = "0\.2\.0"/);
  assert.match(out, /serde = \{ version = "1" \}/, 'dependency versions untouched');
  assert.equal(cargoVersion(t), '0.1.0');
  assert.equal(cargoVersion(out), '0.2.0');
});

test('package.json and changelog', () => {
  assert.equal(bumpJson('{\n  "name": "x",\n  "version": "0.1.0"\n}', '1.0.0'), '{\n  "name": "x",\n  "version": "1.0.0"\n}');
  assert.equal(bumpChangelog('# C\n\n## Unveröffentlicht\n\n### A\n', '0.2.0', '2027-01-05'), '# C\n\n## Unveröffentlicht\n\n## 0.2.0 – 2027-01-05\n\n### A\n');
});

test('changelog section of one version', () => {
  const t = '# C\n\n## Unveröffentlicht\n\n## 0.2.0 – 2027-01-05\n\n### A\n- eins\n\n## 0.2.0-1 – 2027-01-02\n- vorab\n\n## 0.1.0 – 2027-01-01\n- alt\n';
  assert.equal(changelogSection(t, '0.2.0'), '### A\n- eins');
  assert.equal(changelogSection(t, '0.2.0-1'), '- vorab');
  assert.equal(changelogSection(t, '0.1.0'), '- alt');
  assert.equal(changelogSection(t, '0.3.0'), '');
  assert.equal(changelogSection(bumpChangelog(t, '0.3.0', '2027-02-01'), '0.3.0'), '', 'heading without text');
});

test('the version in the code has a text in the CHANGELOG (without it there is no release)', () => {
  const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');
  const version = cargoVersion(read('Cargo.toml'));
  assert.equal(JSON.parse(read('apps/launcher/package.json')).version, version);
  assert.notEqual(changelogSection(read('CHANGELOG.md'), version), '');
});

test('version format (the Windows .msi only takes a number after the hyphen)', () => {
  assert.ok(isVersion('0.2.0') && isVersion('1.0.0-1'));
  for (const bad of ['v0.2.0', '0.2', '1.0.0-beta.1', '1.0.0-', undefined]) assert.ok(!isVersion(bad), String(bad));
});
