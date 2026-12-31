import assert from 'node:assert/strict';
import { once } from 'node:events';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { after, before, beforeEach, test } from 'node:test';
import { draft, INSTALL, open, verify } from './release.mjs';
import { pair } from './test-keys.mjs';

// A small GitHub: releases and their files in memory, only on 127.0.0.1.
let server;
let env;
let releases;
let assets; // id → { name, data }
let calls;
let placeholders; // so many drafts get "untagged-…" first
const REPO = '/repos/me/launcher';

before(async () => {
  server = createServer(async (req, res) => {
    const chunks = [];
    for await (const c of req) chunks.push(c);
    const path = req.url.slice(REPO.length).replace(/\?.*/, '');
    calls.push(`${req.method} ${path}`);
    const send = (code, body) => res.writeHead(code, { 'Content-Type': 'application/json' }).end(body && JSON.stringify(body));
    const id = Number(/(\d+)(\/assets)?$/.exec(path)?.[1]);
    if (req.headers.authorization !== 'Bearer token') return send(401);
    if (req.method === 'POST' && path === '/releases') {
      const body = JSON.parse(Buffer.concat(chunks));
      placeholders -= 1;
      const release = { id: 100 + releases.length + calls.length, ...body, tag_name: placeholders >= 0 ? 'untagged-abc' : body.tag_name };
      releases.push(release);
      return send(201, release);
    }
    if (req.method === 'DELETE') {
      releases = releases.filter((r) => r.id !== id);
      return send(204);
    }
    if (path === '/releases') return send(200, releases);
    if (path.startsWith('/releases/tags/')) {
      const r = releases.find((x) => !x.draft && x.tag_name === path.split('/').pop());
      return r ? send(200, r) : send(404);
    }
    if (path.endsWith('/assets')) return send(200, [...assets].map(([i, a]) => ({ id: i, name: a.name })));
    if (path.startsWith('/releases/assets/') && assets.has(id)) return res.writeHead(200).end(assets.get(id).data);
    const r = releases.find((x) => x.id === id);
    return r ? send(200, r) : send(404);
  }).listen(0, '127.0.0.1');
  await once(server, 'listening');
});
after(() => server.close());

const { pubkey, sign } = pair();
beforeEach(() => {
  [releases, assets, calls, placeholders] = [[], new Map(), [], 0];
  env = {
    GITHUB_API_URL: `http://127.0.0.1:${server.address().port}`,
    GITHUB_SERVER_URL: 'https://github.example',
    GITHUB_REPOSITORY: 'me/launcher',
    GITHUB_REF_NAME: 'v0.2.0',
    GH_TOKEN: 'token',
    RELEASE_ID: '7',
    DBL_UPDATER_PUBKEY: pubkey,
  };
});

const files = (v = '0.2.0') => ({
  cargo: `[workspace.package]\nversion = "${v}"\n`,
  pkg: `{ "version": "${v}" }`,
  changelog: `# C\n\n## Unveröffentlicht\n\n## ${v} – 2027-01-05\n\n### Neu\n- Import mit \`Prism\`\n\n## 0.1.0 – 2027-01-01\n- alt\n`,
});

test('a new tag gets one draft with the changelog; a re-run takes the same one', async () => {
  const first = await draft(env, files());
  assert.equal(first.notes, 'Neu\n- Import mit Prism', 'plain text for the launcher');
  assert.equal(releases.length, 1);
  assert.equal(releases[0].body, `### Neu\n- Import mit \`Prism\`\n\n${INSTALL}`);
  assert.deepEqual([releases[0].draft, releases[0].prerelease], [true, false]);
  assert.deepEqual(await draft(env, files()), first);
  assert.equal(releases.length, 1);
});

test('the installation help names only files that are really built', () => {
  const { targets } = JSON.parse(readFileSync(new URL('../apps/launcher/src-tauri/tauri.conf.json', import.meta.url), 'utf8')).bundle;
  const named = [...INSTALL.matchAll(/`\.(\w+)`/g)].map(([, ending]) => ending.toLowerCase());
  assert.deepEqual(named.filter((ending) => !targets.includes(ending)), []);
  assert.ok(named.length >= 3);
});

test('number after the hyphen: pre-release', async () => {
  env.GITHUB_REF_NAME = 'v0.3.0-1';
  await draft(env, files('0.3.0-1'));
  assert.equal(releases[0].prerelease, true);
});

test('published versions stay untouched', async () => {
  releases = [{ id: 7, draft: false, tag_name: 'v0.2.0' }];
  await assert.rejects(draft(env, files()), /schon veröffentlicht/);
  await assert.rejects(open(env), /schon veröffentlicht/);
  assert.ok(!calls.some((c) => c.startsWith('POST')));
  releases[0].draft = true;
  await open(env);
});

test('tag and version in the code must be the same, and the changelog must say something', async () => {
  await assert.rejects(draft(env, files('0.1.0')), /im Code steht aber Version 0\.1\.0/);
  await assert.rejects(draft(env, { ...files(), pkg: '{ "version": "0.1.9" }' }), /0\.1\.9/);
  await assert.rejects(draft(env, { ...files(), changelog: '## Unveröffentlicht\n\n## 0.2.0 – 2027-01-05\n' }), /CHANGELOG/);
  assert.deepEqual(calls, [], 'nothing was asked or created');
});

test('a draft with a placeholder tag is replaced', async () => {
  placeholders = 2;
  const { id } = await draft(env, files(), 0);
  assert.deepEqual(releases.map((r) => [r.id, r.tag_name]), [[id, 'v0.2.0']]);
});

test('several drafts for one tag: stop instead of guessing', async () => {
  releases = [1, 2].map((id) => ({ id, draft: true, tag_name: 'v0.2.0' }));
  await assert.rejects(draft(env, files()), /2 Entwürfe/);
});

/** A complete draft as the four builds leave it behind. */
function complete() {
  const platforms = {};
  const add = (id, name, ...keys) => {
    assets.set(id, { name, data: `data of ${name}` });
    for (const k of keys) platforms[k] = { url: `${env.GITHUB_API_URL}${REPO}/releases/assets/${id}`, signature: sign(`data of ${name}`) };
  };
  add(1, 'a_x64-setup.exe', 'windows-x86_64-nsis');
  add(2, 'a_x64.msi', 'windows-x86_64', 'windows-x86_64-msi');
  add(3, 'a_aarch64.app.tar.gz', 'darwin-aarch64', 'darwin-aarch64-app');
  add(4, 'a_x64.app.tar.gz', 'darwin-x86_64', 'darwin-x86_64-app');
  add(5, 'a_amd64.AppImage', 'linux-x86_64', 'linux-x86_64-appimage');
  return { version: '0.2.0', platforms };
}
const publish = (latest) => assets.set(99, { name: 'latest.json', data: JSON.stringify(latest) });

test('complete draft: no problems, every package is loaded once', async () => {
  publish(complete());
  assert.deepEqual((await verify(env)).problems, []);
  assert.equal(calls.filter((c) => c === 'GET /releases/assets/2').length, 1);
});

test('launchers download from the release page, not from the API with its hourly limit', async () => {
  const before = complete();
  publish(before);
  const { latest } = await verify(env);
  assert.equal(latest.platforms['windows-x86_64-nsis'].url, 'https://github.example/me/launcher/releases/download/v0.2.0/a_x64-setup.exe');
  assert.ok(Object.values(latest.platforms).every(({ url }) => url.startsWith('https://github.example/me/launcher/releases/download/v0.2.0/a_')));
  for (const [key, { signature }] of Object.entries(before.platforms)) assert.equal(latest.platforms[key].signature, signature);

  // One build again: its entry is new, the others keep the address of the page.
  latest.platforms['linux-x86_64'].url = before.platforms['linux-x86_64'].url;
  publish(latest);
  const again = await verify(env);
  assert.deepEqual(again.problems, []);
  assert.equal(again.latest.platforms['linux-x86_64'].url, 'https://github.example/me/launcher/releases/download/v0.2.0/a_amd64.AppImage');
});

test('missing latest.json or system is named', async () => {
  assert.match((await verify(env)).problems.join(), /latest\.json fehlt/);
  const latest = complete();
  delete latest.platforms['darwin-x86_64'];
  publish(latest);
  assert.deepEqual((await verify(env)).problems, ['macOS (Intel) fehlt in latest.json. Unter Actions diesen einen Build neu starten.']);
});

test('what an installed launcher would reject is found', async () => {
  const problem = async (change) => {
    const latest = complete();
    change(latest, latest.platforms['linux-x86_64']);
    publish(latest);
    return (await verify(env)).problems.join('\n');
  };
  assert.match(await problem((l) => (l.version = '0.1.0')), /nennt Version 0\.1\.0/);
  assert.match(await problem((_, p) => (p.url = p.url.replace('/5', '/55'))), /linux-x86_64: Das Paket .* gibt es in diesem Entwurf nicht/);
  assert.match(await problem((_, p) => (p.url = 'https://example.com/releases/assets/5')), /gibt es in diesem Entwurf nicht/);
  assert.match(await problem((_, p) => (p.signature = pair().sign('data of a_amd64.AppImage'))), /Unterschrift/);
  assert.match(await problem(() => (assets.get(5).data = 'broken')), /Unterschrift/);
  assert.match(await problem((_, p) => (p.signature = sign('data of a_amd64.AppImage', 'timestamp:1\tversion:0.1.0'))), /Unterschrift/);
});
