// Release-Workflow (getestet in release.test.mjs):
//   node scripts/release.mjs draft    Tag und Version prüfen, Entwurf anlegen oder den vorhandenen nehmen
//   node scripts/release.mjs open     Abbruch, wenn diese Version inzwischen veröffentlicht ist
//   node scripts/release.mjs verify   latest.json und Update-Pakete prüfen wie ein installierter Launcher; schreibt
//                                     latest.json mit den Adressen der Downloadseite in den aktuellen Ordner
import { randomUUID } from 'node:crypto';
import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';
import { matches, signedVersion } from './update-key.mjs';
import { cargoVersion, changelogSection } from './version.mjs';

// Every installed launcher looks for one of these in latest.json.
const SYSTEMS = {
  'windows-x86_64': 'Windows',
  'darwin-aarch64': 'macOS (Apple Silicon)',
  'darwin-x86_64': 'macOS (Intel)',
  'linux-x86_64': 'Linux',
};

// On the release page below the changelog. The update notice in the launcher does not need it.
export const INSTALL = `### So installierst du ihn

- **Windows:** Lade unten die Datei, die auf \`_x64-setup.exe\` endet, und öffne sie. Meldet Windows „Der Computer wurde durch Windows geschützt“, klick auf „Weitere Informationen“ und dann auf „Trotzdem ausführen“. Die Warnung kommt, weil der Launcher noch keine gekaufte Signatur hat.
- **Mac:** Lade die Datei, die auf \`.dmg\` endet: \`aarch64\` für Macs mit Apple-Chip (M1 und neuer), \`x64\` für Macs mit Intel. Zieh den Launcher in „Programme“ und öffne ihn einmal. Danach: Systemeinstellungen → Datenschutz & Sicherheit → „Dennoch öffnen“.
- **Linux:** \`.deb\` für Ubuntu und Debian, \`.AppImage\` für alle anderen (vorher ausführbar machen).

Danach im Launcher mit Microsoft anmelden, eine Instanz anlegen und spielen. Neue Versionen holt er sich selbst.`;

const versionOf = (env) => env.GITHUB_REF_NAME.replace(/^v/, '');
const published = (tag) => new Error(`${tag} ist schon veröffentlicht. Bitte eine neue Version taggen.`);

function github(env) {
  return async (path, { method = 'GET', body, accept = 'application/vnd.github+json', missing = false } = {}) => {
    const res = await fetch(`${env.GITHUB_API_URL}/repos/${env.GITHUB_REPOSITORY}${path}`, {
      method,
      headers: { Accept: accept, Authorization: `Bearer ${env.GH_TOKEN}`, 'X-GitHub-Api-Version': '2022-11-28' },
      body: body && JSON.stringify(body),
    });
    if (missing && res.status === 404) return null;
    if (!res.ok) throw new Error(`GitHub antwortet mit ${res.status} auf ${method} ${path}.`);
    return res;
  };
}

/** `files`: contents of Cargo.toml, package.json (launcher) and CHANGELOG.md. */
export async function draft(env, files, wait = 5000) {
  const api = github(env);
  const tag = env.GITHUB_REF_NAME;
  const version = versionOf(env);
  // Otherwise latest.json would name the old version and no launcher would ever see the update.
  for (const inCode of [cargoVersion(files.cargo), JSON.parse(files.pkg).version]) {
    if (inCode !== version) {
      throw new Error(`Der Tag heißt ${tag}, im Code steht aber Version ${inCode}. Erst „bump ${version}“ ausführen und committen, dann neu taggen (docs/RELEASE.md).`);
    }
  }
  const notes = changelogSection(files.changelog, version);
  if (!notes) throw new Error(`Im CHANGELOG steht nichts unter „## ${version}“. Das ist der Text für „Neu in dieser Version“.`);
  if (await api(`/releases/tags/${tag}`, { missing: true })) throw published(tag);

  // A re-run takes the draft of the first run; a second one would split the installers.
  const drafts = (await (await api('/releases?per_page=100')).json()).filter((r) => r.draft && r.tag_name === tag);
  if (drafts.length > 1) throw new Error(`Für ${tag} gibt es ${drafts.length} Entwürfe. Unter Releases alle löschen, dann neu starten.`);
  let release = drafts[0];
  for (let i = 0; !release && i < 12; i += 1) {
    const created = await (
      await api('/releases', {
        method: 'POST',
        body: {
          tag_name: tag,
          name: `Darkbot Launcher ${tag}`,
          body: `${notes}\n\n${INSTALL}`,
          draft: true,
          prerelease: version.includes('-'),
        },
      })
    ).json();
    if (created.tag_name === tag) {
      release = created;
    } else {
      // Right after a push GitHub may not know the tag yet and uses a placeholder ("untagged-…").
      await api(`/releases/${created.id}`, { method: 'DELETE' });
      await sleep(wait);
    }
  }
  if (!release) throw new Error(`GitHub kennt den Tag ${tag} noch nicht. In ein paar Minuten neu starten.`);
  // The launcher shows plain text.
  return { id: release.id, notes: notes.replace(/^#+ /gm, '').replace(/\n{2,}/g, '\n').replace(/`/g, '') };
}

/** "Re-run failed jobs" skips `draft`; an already published version must not change any more. */
export async function open(env) {
  const release = await (await github(env)(`/releases/${env.RELEASE_ID}`)).json();
  if (!release.draft) throw published(env.GITHUB_REF_NAME);
}

/**
 * All problems found: the builds write latest.json one after the other and can overwrite each other's entries.
 * And `latest` with the addresses everybody downloads from. The builds enter those of the API, which answers only
 * 60 times an hour for one internet connection, and many players can share one.
 */
export async function verify(env) {
  const api = github(env);
  const version = versionOf(env);
  const assets = await (await api(`/releases/${env.RELEASE_ID}/assets?per_page=100`)).json();
  const load = async (id) => Buffer.from(await (await api(`/releases/assets/${id}`, { accept: 'application/octet-stream' })).arrayBuffer());
  const rerun = 'Unter Actions diesen einen Build neu starten.';

  const index = assets.find((a) => a.name === 'latest.json');
  if (!index) return { problems: ['latest.json fehlt im Entwurf. Ohne diese Datei findet kein Launcher das Update.'] };
  const latest = JSON.parse((await load(index.id)).toString('utf8'));
  const problems = Object.entries(SYSTEMS)
    .filter(([key]) => !latest.platforms[key])
    .map(([, name]) => `${name} fehlt in latest.json. ${rerun}`);
  if (latest.version !== version) problems.push(`latest.json nennt Version ${latest.version} statt ${version}.`);

  const inApi = (a) => `${env.GITHUB_API_URL}/repos/${env.GITHUB_REPOSITORY}/releases/assets/${a.id}`;
  const onPage = (a) => `${env.GITHUB_SERVER_URL}/${env.GITHUB_REPOSITORY}/releases/download/${env.GITHUB_REF_NAME}/${a.name}`;
  const files = new Map();
  for (const [key, entry] of Object.entries(latest.platforms)) {
    const { url, signature } = entry;
    // A single build started again leaves the others as they were after the first check.
    const asset = assets.find((a) => url === inApi(a) || url === onPage(a));
    if (!asset) {
      problems.push(`${key}: Das Paket aus latest.json gibt es in diesem Entwurf nicht. ${rerun}`);
      continue;
    }
    if (!files.has(asset.id)) files.set(asset.id, await load(asset.id));
    const ok = matches(env.DBL_UPDATER_PUBKEY, files.get(asset.id), signature) && signedVersion(env.DBL_UPDATER_PUBKEY, signature) === version;
    if (!ok) problems.push(`${key}: Die Unterschrift von ${asset.name} passt nicht. ${rerun}`);
    entry.url = onPage(asset);
  }
  return { problems, latest };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const read = (f) => readFileSync(f, 'utf8');
  const commands = {
    draft: async () => {
      const files = { cargo: read('Cargo.toml'), pkg: read('apps/launcher/package.json'), changelog: read('CHANGELOG.md') };
      const { id, notes } = await draft(process.env, files);
      const end = randomUUID();
      appendFileSync(process.env.GITHUB_OUTPUT, `id=${id}\nnotes<<${end}\n${notes}\n${end}\n`);
      console.log(`Entwurf für ${process.env.GITHUB_REF_NAME} ist bereit.`);
    },
    open: () => open(process.env),
    verify: async () => {
      const { problems, latest } = await verify(process.env);
      if (problems.length) throw new Error(problems.join('\n::error::'));
      writeFileSync('latest.json', JSON.stringify(latest, null, 2));
      console.log('Alle Update-Pakete sind vollständig und richtig unterschrieben.');
    },
  };
  try {
    const run = commands[process.argv[2]];
    if (!run) throw new Error('Aufruf: node scripts/release.mjs draft|open|verify');
    await run();
  } catch (e) {
    console.error(`::error::${e.message}`);
    process.exit(1);
  }
}
