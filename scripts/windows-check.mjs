// Der fertige Installer auf einem frischen Windows, so wie ihn jemand zum ersten Mal benutzt:
//   node scripts/windows-check.mjs ORDNER-MIT-INSTALLERN BILDER-ORDNER
// Still installieren, starten, bedienen (über die Fernsteuerung von WebView2), Minecraft mit Fabric und Java laden,
// beide Wege der Microsoft-Anmeldung bis zu Microsofts Seite gehen, beenden, entfernen. Angemeldet wird niemand.
// Das Ergebnis steht auch auf der Übersichtsseite des Laufs. Läuft in release.yml, nur für Windows.
//
// Nach dem Veröffentlichen, mit dem Installer der vorigen Version (update-check.yml):
//   node scripts/windows-check.mjs ORDNER-MIT-INSTALLER BILDER-ORDNER 0.2.0
// Sie muss 0.2.0 selbst finden, laden und sich damit ersetzen.
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';

const NAME = 'Darkbot Launcher';
const EXE = 'darkbot-launcher.exe';
const PORT = 9333;

/** DLLs, die das Programm beim Start verlangt (Import-Tabelle der exe). */
export function imports(b) {
  const pe = b.readUInt32LE(0x3c);
  const optional = pe + 24;
  const sections = optional + b.readUInt16LE(pe + 20);
  const at = (rva) => {
    for (let s = sections; s < sections + b.readUInt16LE(pe + 6) * 40; s += 40) {
      const start = b.readUInt32LE(s + 12);
      if (rva >= start && rva < start + b.readUInt32LE(s + 16)) return rva - start + b.readUInt32LE(s + 20);
    }
    throw new Error('Import-Tabelle nicht lesbar');
  };
  const names = [];
  const table = b.readUInt32LE(optional + (b.readUInt16LE(optional) === 0x20b ? 120 : 104));
  for (let d = at(table); b.readUInt32LE(d + 12) !== 0; d += 20) {
    const n = at(b.readUInt32LE(d + 12));
    names.push(b.toString('latin1', n, b.indexOf(0, n)));
  }
  return names;
}

/** Gehört nicht zu Windows und fehlt auf einem frischen Gerät (Visual-C++-Laufzeit). */
export const missingOnFreshWindows = (dlls) => dlls.filter((d) => /^(vcruntime|msvcp|concrt|vcomp|mfc)\d*/i.test(d));

const results = [];
const note = (kind, text) => console.log(`::${kind} title=Frisches Windows::${text.replaceAll('%', '%25').replaceAll('\r', '').replaceAll('\n', '%0A')}`);
function check(name, good, detail = '') {
  results.push({ name, good: Boolean(good) });
  console.log(`${good ? 'OK    ' : 'FEHLER'} ${name}${detail ? ` – ${detail}` : ''}`);
  if (!good) note('error', `${name}${detail ? `\n${detail}` : ''}`);
}

const powershell = (code) => execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', code], { encoding: 'utf8' }).trim();
const running = () => Number(powershell(`@(Get-Process ${EXE.replace('.exe', '')} -ErrorAction SilentlyContinue).Count`));
async function until(what, seconds) {
  for (const end = Date.now() + seconds * 1000; ; await sleep(500)) {
    const value = await what();
    if (value || Date.now() > end) return value;
  }
}

/** Steuert die Oberfläche des Launchers über das Chrome-DevTools-Protokoll. */
class Ui {
  static async open() {
    const target = await until(async () => {
      const list = await fetch(`http://127.0.0.1:${PORT}/json/list`).then((r) => r.json(), () => []);
      return list.find((t) => t.type === 'page' && t.url.includes('tauri.localhost'));
    }, 90);
    if (!target) throw new Error('Das Fenster des Launchers ist nicht aufgegangen.');
    const ui = new Ui();
    ui.waiting = new Map();
    ui.next = 0;
    ui.ws = new WebSocket(target.webSocketDebuggerUrl);
    ui.ws.onmessage = (m) => {
      const { id, result, error } = JSON.parse(m.data);
      const p = ui.waiting.get(id);
      ui.waiting.delete(id);
      if (error) p?.reject(new Error(error.message));
      else p?.resolve(result);
    };
    await new Promise((resolve, reject) => {
      ui.ws.onopen = resolve;
      ui.ws.onerror = () => reject(new Error('Keine Verbindung zur Oberfläche.'));
    });
    return ui;
  }

  send(method, params = {}) {
    return new Promise((resolve, reject) => {
      this.waiting.set(++this.next, { resolve, reject });
      this.ws.send(JSON.stringify({ id: this.next, method, params }));
    });
  }

  async run(fn, ...args) {
    const expression = `(${fn})(...${JSON.stringify(args)})`;
    const { result, exceptionDetails } = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  }

  text() {
    return this.run(() => document.body.innerText);
  }

  /** Wartet, bis einer der Texte zu sehen ist, und gibt ihn zurück. */
  async see(texts, seconds = 20) {
    const list = [texts].flat();
    const found = await until(async () => {
      const now = await this.text();
      return list.find((t) => now.includes(t));
    }, seconds);
    if (!found) throw new Error(`Nicht zu sehen: ${list.join(' / ')}\nZu sehen war:\n${(await this.text()).slice(0, 1500)}`);
    return found;
  }

  /** Klickt einen Knopf nach seiner Aufschrift (oder einer von mehreren), bei einem offenen Dialog den Knopf darin. Er muss sichtbar sein wie für die Maus. */
  async click(labels, seconds = 20, inside = 'body') {
    const list = [labels].flat();
    const clicked = await until(
      () =>
        this.run((wanted, part) => {
          const same = (b) => wanted.includes(b.innerText.trim()) || wanted.includes(b.getAttribute('aria-label'));
          const dialog = [...document.querySelectorAll('dialog[open], [role=dialog][aria-modal=true]')].at(-1);
          const reachable = (b) => {
            b.scrollIntoView({ block: 'center', behavior: 'instant' });
            const { x, y, width, height } = b.getBoundingClientRect();
            return b.contains(document.elementFromPoint(x + width / 2, y + height / 2));
          };
          const usable = [...(dialog ?? document.querySelector(part)).querySelectorAll('button, a')].filter((b) => same(b) && !b.disabled && reachable(b));
          const button = usable.at(-1);
          button?.click();
          return Boolean(button);
        }, list, inside),
      seconds,
    );
    if (!clicked) throw new Error(`Kein Knopf „${list.join('“ / „')}“.\nZu sehen war:\n${(await this.text()).slice(0, 1500)}`);
  }

  /** Eine Seite über die Leiste links: „Mods“ heißt auch ein Knopf in jedem Profil. */
  page(label) {
    return this.click(label, 20, 'nav');
  }

  escape() {
    return this.run(() => void window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })));
  }

  async picture(file) {
    const { data } = await this.send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(file, Buffer.from(data, 'base64'));
  }
}

function desktopPicture(file) {
  powershell(`Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b = [Windows.Forms.SystemInformation]::VirtualScreen;
    $p = New-Object Drawing.Bitmap $b.Width, $b.Height; $g = [Drawing.Graphics]::FromImage($p);
    $g.CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size); $p.Save('${file}')`);
}

/**
 * Zwei Einstellungen des Geräts, nur für die Dauer der Prüfung:
 * Die Fernsteuerung der Oberfläche. Mit Admin-Rechten (wie auf GitHub) übergeht WebView2 die Umgebungsvariable
 * WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS und achtet nur hierauf. Und Edge zeigt gleich die Seite statt seiner Ersteinrichtung.
 */
function testSettings(on) {
  const edge = 'HKLM\\Software\\Policies\\Microsoft\\Edge';
  const all = [
    [`${edge}\\WebView2\\AdditionalBrowserArguments`, EXE, 'REG_SZ', `--remote-debugging-port=${PORT} --remote-allow-origins=*`],
    [edge, 'HideFirstRunExperience', 'REG_DWORD', '1'],
  ];
  for (const [key, name, type, value] of all) {
    const { status, stderr } = spawnSync('reg', on ? ['add', key, '/v', name, '/t', type, '/d', value, '/f'] : ['delete', key, '/v', name, '/f'], { encoding: 'utf8' });
    if (on && status !== 0) throw new Error(`Fernsteuerung nicht möglich, bitte als Administrator starten. ${stderr}`);
  }
}

const start = (exe) => spawn(exe, [], { detached: true, stdio: 'ignore' }).unref();

/** Schließt das Fenster wie mit dem X und wartet, bis das Programm weg ist. */
async function close() {
  powershell(`Get-Process ${EXE.replace('.exe', '')} | ForEach-Object { $_.CloseMainWindow() } | Out-Null`);
  return until(() => running() === 0, 20);
}

async function use(ui, texts, out) {
  const pic = (name) => ui.picture(join(out, `${name}.png`));
  const data = join(homedir(), '.darkbot-launcher');

  await ui.see(texts['tutorial.welcome.title'], 40);
  await pic('1-erster-start');
  check('Einführung beim ersten Start', true);
  await ui.click(texts['tutorial.skip']);

  // Der große Knopf geht vom ersten Start an, auch ohne Profil. Zuerst fragt er nach dem Konto.
  await ui.page(texts['nav.home']);
  await ui.see(texts['home.newest']);
  await ui.click(texts['home.play']);
  await ui.see(texts['account.passwordNote']);
  check('„Spielen“ geht ohne Profil und führt zur Anmeldung', true);
  await ui.escape();

  // Anmeldung mit Code: Microsoft muss die Registrierung des Launchers annehmen und einen Code geben.
  await ui.click(texts['account.signIn']);
  await ui.see(texts['login.title']);
  await ui.click(texts['account.signInCode']);
  await ui.see(texts['login.codeIntro'], 40);
  const code = await ui.run(() => {
    const p = document.querySelector('[role=dialog] .select-all');
    const shown = p.innerText;
    p.innerText = '••••••••'; // gehört nicht in ein Bild
    return { ok: /^[A-Z0-9]{6,12}$/.test(shown), address: document.body.innerText.match(/https:\/\/\S+/)?.[0] };
  });
  await pic('2-anmeldung-mit-code');
  check('Microsoft gibt einen Anmelde-Code', code.ok && /^https:\/\/(www\.)?microsoft\.com\//.test(code.address ?? ''), code.address);
  await ui.click(texts['login.cancel']);

  // Anmeldung im Browser: Der Launcher öffnet Microsofts Seite im Browser des Geräts.
  await ui.see(texts['account.signInCode']);
  await ui.click(texts['account.signIn']);
  await ui.see(texts['login.step.waiting_for_browser']);
  const titles = () => powershell("(Get-Process | Where-Object { $_.MainWindowTitle -and $_.ProcessName -match 'edge|chrome|firefox' }).MainWindowTitle -join ' | '");
  const page = await until(() => /sign in|anmelden/i.test(titles()) && titles(), 60);
  await sleep(4000);
  desktopPicture(join(out, '3-anmeldung-im-browser.png'));
  check('Browser öffnet Microsofts Anmeldeseite', page && !(await ui.text()).includes(texts['login.browserFailed']), page || titles());
  await ui.click(texts['login.cancel']);
  await ui.see(texts['account.signInCode']);
  await ui.escape();

  // Ein Profil mit Fabric: lädt Minecraft, den Mod-Loader und Java von den echten Servern.
  await ui.page(texts['nav.instances']);
  await ui.click(texts['profiles.new']);
  await until(() => ui.run(() => Boolean(document.querySelector('dialog[open] input[value=fabric]'))), 20);
  await ui.run(() => document.querySelector('dialog[open] input[value=fabric]').click());
  await ui.see(texts['profiles.loaderVersion'].replace('{loader}', 'Fabric'), 40);
  await sleep(1500);
  await pic('4-neues-profil');
  const began = Date.now();
  await ui.click(texts['instances.create'], 40);
  const way = await until(() => ui.run(() => document.querySelector('li [role=progressbar]')?.closest('li').innerText), 60);
  check('Fortschritt steht direkt beim Profil', way, way?.split('\n').find((l) => l.includes('%')));
  await sleep(4000);
  await pic('5-laden');
  const ready = texts['versions.done'].split('{version}').at(-1).split('{')[0].trim();
  await until(async () => (await ui.text()).includes(ready) || (await ui.run(() => Boolean(document.querySelector('[role=alert]')))), 15 * 60);
  await pic('6-geladen');
  const line = (await ui.text()).split('\n').find((l) => l.includes(ready));
  const alert = await ui.run(() => [...document.querySelectorAll('[role=alert]')].map((a) => a.innerText).join(' | '));
  check('Minecraft mit Fabric und Java geladen', line && !alert, `${line ?? ''} ${alert} (${Math.round((Date.now() - began) / 1000)} s)`.trim());
  const java = readdirSync(join(data, 'java'), { recursive: true }).find((f) => /bin[\\/]java\.exe$/.test(f));
  const version = java ? spawnSync(join(data, 'java', java), ['-version'], { encoding: 'utf8' }) : { stderr: 'java.exe fehlt' };
  check('Das geladene Java läuft', version.status === 0, version.stderr.split('\n')[0].trim());

  // Eine Mod von Modrinth, über das Fenster mit allen Profilen.
  const name = await ui.run(() => document.querySelector('main li[aria-label], li[aria-label]').getAttribute('aria-label'));
  await ui.page(texts['nav.mods']);
  await ui.click(texts['mods.install'], 40);
  await ui.click(texts['install.into'].replace('{name}', name), 40);
  const mods = () => readdirSync(join(data, 'instances'), { recursive: true }).filter((f) => /[\\/]mods[\\/][^\\/]+\.jar$/.test(f));
  await until(() => mods().length > 0, 120);
  await sleep(2000);
  await pic('7-mod-installiert');
  check('Mod von Modrinth ins Profil geladen', mods().length > 0, mods().join(', '));
  await ui.click(texts['ui.close']);

  // Ohne Konto startet nichts, der Launcher bittet um die Anmeldung.
  await ui.page(texts['nav.home']);
  await ui.click(texts['home.play']);
  await ui.see(texts['account.passwordNote']);
  check('„Spielen“ ohne Konto führt zur Anmeldung', true);
  await ui.escape();

  for (const [file, nav] of [['8-skins', 'nav.skins'], ['9-capes', 'nav.capes'], ['10-darkbot', 'nav.darkbot'], ['11-einstellungen', 'nav.settings']]) {
    await ui.page(texts[nav]);
    await sleep(1500);
    await pic(file);
  }
  desktopPicture(join(out, '12-fenster.png'));
}

/** Die installierte vorige Version holt sich `version` und startet neu. */
async function replaceItself(ui, texts, version, out, installed) {
  const before = installed();
  await ui.see(texts['tutorial.welcome.title'], 40);
  await ui.click(texts['tutorial.skip']);
  await ui.see(texts['update.ready'].replace('{version}', version), 180);
  await ui.picture(join(out, '1-update-bereit.png'));
  check(`${before} findet und lädt ${version}`, before !== version);
  await ui.click([texts['update.now'], 'Jetzt neu starten', 'Restart now']); // die letzten beiden bis 0.1.1
  ui.ws.close();
  await until(() => installed() === version, 180);
  check(`${version} ist installiert`, installed() === version, installed());
  const next = await Ui.open();
  await next.see(texts['update.installed'].replace('{version}', version), 60);
  await sleep(2000);
  await next.picture(join(out, '2-nach-dem-update.png'));
  check('Der Launcher ist von selbst wieder da und nennt die neue Version', running() === 1, String(running()));
  next.ws.close();
  check('Schließen beendet den Launcher', await close());
}

async function main([folder, out, version]) {
  if (process.platform !== 'win32' || !folder || !out) throw new Error('Aufruf (nur Windows): node scripts/windows-check.mjs INSTALLER-ORDNER BILDER-ORDNER [NEUE-VERSION]');
  mkdirSync(out, { recursive: true });
  const files = readdirSync(folder, { recursive: true }).map((f) => join(folder, f));
  const setup = files.find((f) => /_x64-setup\.exe$/.test(f));
  const msi = files.find((f) => /_x64_.*\.msi$/.test(f));
  const home = join(process.env.LOCALAPPDATA, NAME);
  const exe = join(home, EXE);
  const links = [join(process.env.APPDATA, 'Microsoft/Windows/Start Menu/Programs', `${NAME}.lnk`), join(homedir(), 'Desktop', `${NAME}.lnk`)];
  const entry = () => spawnSync('reg', ['query', `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\${NAME}`], { encoding: 'utf8' });
  const installed = () => /DisplayVersion\s+REG_SZ\s+(\S+)/.exec(entry().stdout)?.[1];
  if (!setup) throw new Error(`Kein Installer in ${folder}`);
  console.log(powershell('(Get-CimInstance Win32_OperatingSystem).Caption + " " + [Environment]::OSVersion.Version'));
  if (existsSync(exe) || existsSync(join(homedir(), '.darkbot-launcher'))) throw new Error('Hier war der Launcher schon einmal, das ist kein frisches Windows.');

  const { status } = spawnSync(setup, ['/S'], { timeout: 240_000 });
  check('Installieren ohne Rückfrage', status === 0 && existsSync(exe), `Ende ${status}`);
  if (!existsSync(exe)) return;
  check('Startmenü, Desktop und „Apps“', links.every(existsSync) && entry().status === 0, installed());
  const foreign = missingOnFreshWindows(imports(readFileSync(exe)));
  check('Braucht nichts, was auf einem frischen Windows fehlt', foreign.length === 0, foreign.join(', '));

  const { en } = await import('../apps/launcher/src/i18n/en.ts');
  const { de } = await import('../apps/launcher/src/i18n/de.ts');
  const began = Date.now();
  let ui;
  try {
    testSettings(true);
    start(exe);
    ui = await Ui.open();
    const texts = (await ui.see([en['nav.settings'], de['nav.settings']], 60)) === de['nav.settings'] ? de : en;
    check('Launcher startet', true, `${((Date.now() - began) / 1000).toFixed(1)} s`);
    if (version) return await replaceItself(ui, texts, version, out, installed);
    await use(ui, texts, out);

    // Ein zweiter Start holt nur das offene Fenster nach vorn.
    spawnSync(exe, [], { timeout: 20_000 });
    check('Zweiter Start: weiter nur ein Launcher', running() === 1, String(running()));
    ui.ws.close();
    check('Schließen beendet den Launcher', await close());

    start(exe);
    ui = await Ui.open();
    await ui.see(texts['home.welcome'], 60);
    await sleep(3000);
    const again = await ui.text();
    await ui.picture(join(out, '13-zweiter-start.png'));
    check('Nach dem Neustart ist das Profil noch da', !again.includes(texts['home.newest']) && !again.includes(texts['tutorial.welcome.title']));
    ui.ws.close();
    await close();
  } catch (e) {
    check('Bedienung', false, e.message);
    try {
      desktopPicture(join(out, 'fehler-fenster.png'));
      await ui?.picture(join(out, 'fehler.png'));
    } catch (f) {
      console.log(String(f));
    }
    spawnSync('taskkill', ['/F', '/T', '/IM', EXE]);
  } finally {
    testSettings(false);
  }

  const data = join(homedir(), '.darkbot-launcher');
  spawnSync(join(home, 'uninstall.exe'), ['/S'], { timeout: 120_000 });
  // Der Entferner arbeitet aus einer Kopie weiter, wenn dieser Aufruf schon zurück ist: erst das Programm, dann der Rest.
  const left = () => [...[exe, ...links].filter(existsSync), ...(entry().status === 0 ? ['Eintrag unter „Apps“'] : [])].join(', ');
  await until(() => !left(), 60);
  check('Entfernen: Programm, Verknüpfungen und Eintrag weg', !left(), left());
  check('Entfernen: Profile und Welten bleiben', existsSync(join(data, 'instances')));

  if (msi) {
    // Er nimmt den Ordner einer früheren Installation, sonst „Programme“.
    const where = () => [join(process.env.ProgramFiles, NAME, EXE), exe].find((f) => existsSync(f));
    const put = spawnSync('msiexec', ['/i', msi, '/qn', '/norestart'], { timeout: 240_000 });
    const there = where();
    const gone = spawnSync('msiexec', ['/x', msi, '/qn', '/norestart'], { timeout: 240_000 });
    check('MSI: installieren und entfernen', put.status === 0 && there && gone.status === 0 && !where(), `Ende ${put.status} und ${gone.status}, ${there ?? 'kein Programm gefunden'}`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await main(process.argv.slice(2));
  } catch (e) {
    check('Ablauf', false, e.message);
  }
  const good = results.filter((r) => r.good);
  note(good.length === results.length ? 'notice' : 'warning', `${good.length} von ${results.length} in Ordnung:\n${good.map((r) => r.name).join('\n')}`);
  process.exitCode = good.length === results.length ? 0 : 1;
}
