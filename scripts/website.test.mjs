import assert from 'node:assert/strict';
import { linkSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { control, pageAllowsGitHub, save } from './website.mjs';

const asset = (name, n) => ({
  name,
  size: 1000 + n,
  digest: `sha256:${String(n).repeat(64)}`,
  browser_download_url: `https://github.com/Kilxlua1973/DarkbotLauncher/releases/download/v0.1.0/${name}`,
});
const release = (assets) => ({ tag_name: 'v0.1.0', published_at: '2026-12-31T18:00:00Z', assets });
const all = [
  'latest.json',
  'Darkbot.Launcher_0.1.0_x64_en-US.msi',
  'Darkbot.Launcher_0.1.0_x64-setup.exe.sig',
  'Darkbot.Launcher_0.1.0_x64-setup.exe',
  'Darkbot.Launcher_aarch64.app.tar.gz',
  'Darkbot.Launcher_0.1.0_aarch64.dmg',
  'Darkbot.Launcher_0.1.0_x64.dmg',
  'Darkbot.Launcher_0.1.0_amd64.AppImage',
  'Darkbot.Launcher_0.1.0_amd64.deb',
].map(asset);

test('one download per system and chip, with size and checksum', () => {
  const { json, missing } = control(release(all));
  assert.deepEqual(missing, []);
  assert.deepEqual([json.available, json.version, json.released_at], [true, '0.1.0', '2026-12-31T18:00:00Z']);
  assert.deepEqual(json.files.map((f) => `${f.os} ${f.arch} ${f.type}`), [
    'windows x86_64 exe',
    'macos aarch64 dmg',
    'macos x86_64 dmg',
    'linux x86_64 AppImage',
    'linux x86_64 deb',
  ]);
  assert.deepEqual(json.files[0], {
    os: 'windows',
    arch: 'x86_64',
    type: 'exe',
    url: 'https://github.com/Kilxlua1973/DarkbotLauncher/releases/download/v0.1.0/Darkbot.Launcher_0.1.0_x64-setup.exe',
    sha256: '3'.repeat(64),
    size_bytes: 1003,
  });
});

test('a file without a checksum is left out and named', () => {
  const { json, missing } = control(release([all[3], { ...all[5], digest: null }]));
  assert.deepEqual(json.files.map((f) => f.os), ['windows']);
  assert.deepEqual(missing, ['macos aarch64 (dmg)', 'macos x86_64 (dmg)', 'linux x86_64 (AppImage)', 'linux x86_64 (deb)']);
});

test('a release without installers never reaches the page', () => {
  assert.throws(() => control(release([all[0]])), /v0\.1\.0 hat keine Installer/);
});

test('a page that would show an empty download is noticed before', () => {
  const dir = mkdtempSync(join(tmpdir(), 'dbl-website-'));
  const target = join(dir, 'launcher.json');
  const page = (allowed) => writeFileSync(join(dir, 'launcher.js'), `const ok = f => /^https:\\/\\/${allowed}\\//.test(f.url);`);
  try {
    assert.equal(pageAllowsGitHub(target), true, 'no page there: nothing to say');
    page('([a-z0-9-]+\\.)?dark-bot\\.eu');
    assert.equal(pageAllowsGitHub(target), false);
    page('github\\.com\\/Kilxlua1973');
    assert.equal(pageAllowsGitHub(target), true);
  } finally {
    rmSync(dir, { recursive: true });
  }
});

test('the new file replaces the old one; a hard-linked backup stays as it was', () => {
  const dir = mkdtempSync(join(tmpdir(), 'dbl-website-'));
  const target = join(dir, 'launcher.json');
  try {
    writeFileSync(target, 'old');
    linkSync(target, join(dir, 'backup'));
    save(target, { version: '0.1.1' });
    assert.deepEqual(JSON.parse(readFileSync(target, 'utf8')), { version: '0.1.1' });
    assert.equal(readFileSync(join(dir, 'backup'), 'utf8'), 'old');
    assert.deepEqual(readdirSync(dir).sort(), ['backup', 'launcher.json']);
  } finally {
    rmSync(dir, { recursive: true });
  }
});
