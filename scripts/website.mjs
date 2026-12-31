// Download auf dark-bot.eu/launcher (getestet in website.test.mjs):
//   node scripts/website.mjs WEBSEITE/db/launcher.json
// Schreibt die Datei, aus der die Seite ihre Download-Knöpfe baut: die neueste veröffentlichte Version mit
// Adresse, Größe und SHA-256 jeder Datei, alles von GitHub. Antwortet GitHub nicht, bleibt die alte Datei stehen.
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const LATEST = 'https://api.github.com/repos/Kilxlua1973/DarkbotLauncher/releases/latest';
// Named by Tauri. The .msi stays out: a second installer for Windows would only raise questions.
const FILES = [
  { os: 'windows', arch: 'x86_64', type: 'exe', name: /_x64-setup\.exe$/ },
  { os: 'macos', arch: 'aarch64', type: 'dmg', name: /_aarch64\.dmg$/ },
  { os: 'macos', arch: 'x86_64', type: 'dmg', name: /_x64\.dmg$/ },
  { os: 'linux', arch: 'x86_64', type: 'AppImage', name: /_amd64\.AppImage$/ },
  { os: 'linux', arch: 'x86_64', type: 'deb', name: /_amd64\.deb$/ },
];

/** `release`: GitHub's answer for one published version. `missing`: what the page cannot offer. */
export function control(release) {
  const files = [];
  const missing = [];
  for (const { name, ...file } of FILES) {
    const asset = release.assets.find((a) => name.test(a.name));
    const sha256 = /^sha256:([0-9a-f]{64})$/.exec(asset?.digest)?.[1];
    if (sha256) files.push({ ...file, url: asset.browser_download_url, sha256, size_bytes: asset.size });
    else missing.push(`${file.os} ${file.arch} (${file.type})`);
  }
  if (!files.length) throw new Error(`${release.tag_name} hat keine Installer.`);
  return {
    json: {
      available: true,
      version: release.tag_name.replace(/^v/, ''),
      released_at: release.published_at,
      requirements: 'Minecraft: Java Edition',
      files,
    },
    missing,
  };
}

/** Shows the page downloads from GitHub? Its script lies next to the file and drops every other address. */
export function pageAllowsGitHub(target) {
  const script = join(dirname(target), 'launcher.js');
  return !existsSync(script) || /github\\?\.com/.test(readFileSync(script, 'utf8'));
}

/** Never half a file for a visitor; a hard-linked backup keeps the old one. */
export function save(target, json) {
  writeFileSync(`${target}.new`, `${JSON.stringify(json, null, 2)}\n`);
  renameSync(`${target}.new`, target);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const target = process.argv[2];
    if (!target) throw new Error('Aufruf: node scripts/website.mjs WEBSEITE/db/launcher.json');
    if (!pageAllowsGitHub(target)) {
      throw new Error('Die Seite zeigt noch keine Downloads von GitHub und bliebe leer. Erst einmalig umstellen (docs/RELEASE.md, „Download auf deiner Webseite“).');
    }
    const res = await fetch(LATEST, { headers: { Accept: 'application/vnd.github+json' } });
    if (res.status === 404) throw new Error('Es gibt noch keine veröffentlichte Version. Erst auf „Publish release“ klicken.');
    if (!res.ok) throw new Error(`GitHub antwortet mit ${res.status}. Später noch einmal versuchen.`);
    const { json, missing } = control(await res.json());
    save(target, json);
    console.log(`${target}: Version ${json.version}, ${json.files.length} Dateien.`);
    if (missing.length) console.warn(`Achtung, im Release fehlt: ${missing.join(', ')}.`);
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
