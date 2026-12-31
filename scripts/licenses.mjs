// Lizenzen aller mitgelieferten Bausteine (getestet in licenses.test.mjs). Im Launcher: Einstellungen → Über und Rechtliches.
//   node scripts/licenses.mjs           schreibt apps/launcher/src/licenses.txt, nach jeder Änderung an den Abhängigkeiten
//   node scripts/licenses.mjs --check   prüft nur, ob die Datei noch stimmt (CI)
// Eine Lizenz, die nicht in ALLOWED steht, hält das Skript an.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, realpathSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, delimiter, dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(ROOT, 'apps/launcher/src/licenses.txt');
const TARGETS = ['x86_64-pc-windows-msvc', 'x86_64-apple-darwin', 'aarch64-apple-darwin', 'x86_64-unknown-linux-gnu'];

// If a package offers a choice, the first one here wins.
const ALLOWED = [
  'MIT', 'ISC', 'BSD-3-Clause', 'Zlib', 'BSL-1.0', 'Unicode-3.0', 'CDLA-Permissive-2.0', 'MIT-0', 'CC0-1.0', '0BSD', 'Unlicense',
  'Apache-2.0', 'Apache-2.0+LLVM-exception', 'MPL-2.0', 'OFL-1.1',
];

/** SPDX expression → the licenses that apply to us. */
export function pick(expression) {
  const tokens = (expression ?? '').replace(/\s*\/\s*/g, ' OR ').replace(/ WITH /g, '+').match(/[()]|[^\s()]+/g) ?? [];
  const rank = (ids) => Math.max(...ids.map((id) => (ALLOWED.includes(id) ? ALLOWED.indexOf(id) : Infinity)));
  let i = 0;
  const atom = () => {
    if (tokens[i] !== '(') return [tokens[i++]];
    i++;
    const inner = or();
    i++;
    return inner;
  };
  const and = () => {
    const all = atom();
    while (tokens[i] === 'AND') { i++; all.push(...atom()); }
    return all;
  };
  const or = () => {
    let best = and();
    while (tokens[i] === 'OR') {
      i++;
      const next = and();
      if (rank(next) < rank(best)) best = next;
    }
    return best;
  };
  const ids = [...new Set(or())];
  if (rank(ids) === Infinity) throw new Error(`Lizenz nicht freigegeben: ${expression || 'keine Angabe'}`);
  return ids;
}

const MIT = (who) => `MIT License

Copyright (c) ${who}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

const BSD = (who) => `Copyright (c) ${who}. All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

   * Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
   * The name of ${who}, or the names of its contributors may not be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;

const APACHE = /Apache License\s+Version 2\.0, January 2004/;

/** Texts that ship with a package, without the Apache text if we use the package under another license. */
export function ownTexts(texts, chosen) {
  return texts.filter((t) => t.trim() && (chosen.some((l) => l.startsWith('Apache')) || !APACHE.test(t)));
}

/** Without a license file of its own: the usual text with the authors named in the package. */
export function standardText({ name, authors }, license, others) {
  const who = authors.map((a) => a.replace(/\s*[<(].*$/, '')).filter(Boolean).join(', ') || `the ${name} authors`;
  if (license === 'MIT') return MIT(who);
  if (license === 'BSD-3-Clause') return BSD(who);
  const text = others.find((p) => p.chosen.length === 1 && p.chosen[0] === license && p.texts.length)?.texts[0];
  if (!text) throw new Error(`${name}: kein Text für ${license}`);
  return text;
}

/** Same text once, with everything it covers above it. */
export function render(packages) {
  const groups = new Map();
  for (const p of packages) {
    for (const raw of p.texts) {
      const text = raw.replace(/\r\n?/g, '\n').replace(/[ \t\f]+$/gm, '').replace(/\n{3,}/g, '\n\n').replace(/^\n+|\n+$/g, '');
      const key = text.replace(/\s+/g, ' ').toLowerCase();
      if (!groups.has(key)) groups.set(key, { text, names: new Set() });
      groups.get(key).names.add([p.name, p.version, `(${p.license})`].filter(Boolean).join(' '));
    }
  }
  const byName = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
  return [...groups.values()]
    .map((g) => ({ text: g.text, names: [...g.names].sort(byName) }))
    .sort((a, b) => byName(a.names[0], b.names[0]))
    .map((g) => `${'═'.repeat(60)}\n${g.names.join('\n')}\n${'─'.repeat(60)}\n${g.text}\n`)
    .join('\n');
}

const INTRO = `Darkbot Launcher: verwendete Bausteine und ihre Lizenzen / third-party software and licenses

Der Darkbot Launcher enthält freie Software anderer. Danke an alle, die daran arbeiten!
Darkbot Launcher includes free software made by others. Thank you to everyone who works on it!

Quelltexte / source code: Rust https://crates.io/crates/NAME · JavaScript https://www.npmjs.com/package/NAME
Das AppImage für Linux enthält zusätzlich Bibliotheken aus Ubuntu 22.04, zum Beispiel GTK, GLib und WebKitGTK (LGPL).
The AppImage for Linux also contains libraries from Ubuntu 22.04 such as GTK, GLib and WebKitGTK (LGPL).
Quelltexte und Lizenzen / source code and licenses: https://packages.ubuntu.com/jammy/
`;

const FILE = /^(licen[sc]e|copying|notice|copyright|unlicense)(?!.*\.(rs|spdx)$)/i;
const textsIn = (dir) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile() && FILE.test(f.name))
    .map((f) => join(f.parentPath, f.name).replaceAll('\\', '/'))
    // libdbus comes from the system, the copy inside the package is not used.
    .filter((f) => !f.includes('/vendor/dbus/'))
    .sort()
    .map((f) => readFileSync(f, 'utf8'));

function rustPackages() {
  const all = new Map();
  const env = { ...process.env, PATH: `${process.env.PATH}${delimiter}${join(homedir(), '.cargo/bin')}` };
  for (const target of TARGETS) {
    const args = ['metadata', '--format-version', '1', '--locked', '--filter-platform', target];
    const meta = JSON.parse(execFileSync('cargo', args, { cwd: ROOT, env, maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'inherit'] }));
    const packages = new Map(meta.packages.map((p) => [p.id, p]));
    const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
    const open = meta.packages.filter((p) => p.name === 'darkbot-launcher').map((p) => p.id);
    const seen = new Set();
    while (open.length) {
      const id = open.pop();
      if (seen.has(id)) continue;
      seen.add(id);
      // Only what ends up in the program, no build tools and tests.
      open.push(...nodes.get(id).deps.filter((d) => d.dep_kinds.some((k) => k.kind === null)).map((d) => d.pkg));
      if (packages.get(id).source) all.set(id, packages.get(id));
    }
  }
  return [...all.values()].map((p) => ({ ...p, dir: dirname(p.manifest_path) }));
}

/** What the interface contains. Tailwind is a build tool, but its base styles end up in the app. */
function jsPackages() {
  const all = new Map();
  const add = (from, name) => {
    let up = from;
    while (!existsSync(join(up, 'node_modules', name))) {
      if (up === dirname(up)) throw new Error(`${name} fehlt, zuerst: corepack pnpm@9.15.4 install`);
      up = dirname(up);
    }
    const dir = realpathSync(join(up, 'node_modules', name));
    if (all.has(dir)) return;
    const pkg = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
    const author = pkg.authors ?? [pkg.author?.name ?? pkg.author ?? ''];
    all.set(dir, { name, version: pkg.version, license: pkg.license, authors: author, dir });
    for (const next of Object.keys(pkg.dependencies ?? {})) add(dir, next);
  };
  const app = join(ROOT, 'apps/launcher');
  const { dependencies } = JSON.parse(readFileSync(join(app, 'package.json'), 'utf8'));
  for (const name of [...Object.keys(dependencies), 'tailwindcss']) add(app, name);
  return [...all.values()];
}

function build() {
  const packages = [...rustPackages(), ...jsPackages()].map((p) => {
    const chosen = pick(p.license);
    return { ...p, chosen, texts: ownTexts(textsIn(p.dir), chosen) };
  });
  for (const p of packages) if (!p.texts.length) p.texts = p.chosen.map((l) => standardText(p, l, packages));
  // Part of every Rust program, and of the Windows build.
  packages.push({ name: 'Rust standard library', license: 'MIT OR Apache-2.0', texts: [MIT('The Rust Project Contributors')] });
  packages.push({ name: 'Microsoft WebView2 Loader', license: 'BSD-3-Clause', texts: [BSD('Microsoft Corporation')] });
  return { packages, text: `${INTRO}\n${render(packages)}` };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const { packages, text } = build();
  if (process.argv[2] !== '--check') writeFileSync(OUT, text);
  else if (!existsSync(OUT) || readFileSync(OUT, 'utf8').replace(/\r\n/g, '\n') !== text) {
    console.error(`::error::${basename(OUT)} passt nicht mehr zu den Abhängigkeiten. Neu erzeugen: node scripts/licenses.mjs`);
    process.exit(1);
  }
  console.log(`${packages.length} Bausteine, ${Math.round(text.length / 1024)} KB`);
}
