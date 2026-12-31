# Veröffentlichen – Schritt für Schritt

Alles, was du einmal einrichten musst, und was du bei jeder neuen Version tust. Bauen macht GitHub,
du klickst am Ende nur auf „Publish“.

## Einmal einrichten

### 1. Repo und Zugang

Das Repo ist <https://github.com/Kilxlua1973/DarkbotLauncher>. Es ist öffentlich: Nur so kann jeder den Launcher
herunterladen, und die Builds sind kostenlos. Hochgeladen wird mit einem Schlüssel, der nur für dieses eine Repo gilt
(„Deploy key“). GitHub nimmt dafür kein Konto-Passwort an.

Konto- und Repo-Name stecken als Update-Adresse fest in jedem Launcher. Soll das Konto anders heißen, dann **vor** der
ersten veröffentlichten Version umbenennen, danach nicht mehr.

So richtest du einen neuen Rechner ein:

1. Schlüssel erzeugen und den öffentlichen Teil anzeigen (ein Passwort dafür ist sinnvoll, leer geht auch):
   ```bash
   ssh-keygen -t ed25519 -f ~/.ssh/darkbotlauncher -C "DarkbotLauncher"
   cat ~/.ssh/darkbotlauncher.pub
   ```
2. Auf GitHub: Repo → **Settings → Deploy keys → Add deploy key**. Bei Key die angezeigte Zeile (`ssh-ed25519 …`)
   einfügen, **Allow write access** ankreuzen, **Add key**.
3. Projekt holen. git merkt sich dabei, dass es für dieses Repo genau diesen Schlüssel nimmt:
   ```bash
   git clone -c core.sshCommand="ssh -F none -i ~/.ssh/darkbotlauncher -o IdentitiesOnly=yes" git@github.com:Kilxlua1973/DarkbotLauncher.git ~/DarkbotLauncher
   ```

Bei der ersten Verbindung fragt ssh, ob der Server stimmt. Steht dort
`SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU`, ist es wirklich GitHub: `yes` eingeben.

### 2. Änderungen hochladen

Einen fertigen Arbeitszweig nach `main` übernehmen und hochladen:

```bash
cd ~/DarkbotLauncher
git switch main
git merge --ff-only auftrag/NAME
git push
```

Bricht `git merge` mit „refusing to merge unrelated histories“ ab, ist `main` auf diesem Rechner nicht der Stand von
GitHub. Dann `main` einmal von dort holen und die drei Befehle wiederholen. **Nie** `--allow-unrelated-histories` benutzen,
auch wenn es im Netz geraten wird: Damit wäre auch der alte Verlauf für immer öffentlich.

```bash
git fetch origin
git branch -m main alt-main
git switch -c main origin/main
```

Danach läuft unter **Actions** automatisch „CI“: alle Tests unter Linux, dazu ein Probebau für Windows und macOS. Grün
heißt, dass man darauf aufbauen kann. Scheitert ein Test nur unter Windows oder macOS, bleibt es trotzdem grün: Das steht
als Warnung („Annotations“) auf der Übersichtsseite des Laufs. Dort nachsehen, vor jeder neuen Version auf jeden Fall.

### 3. Update-Schlüssel erzeugen (damit sich der Launcher selbst aktualisiert)

Das muss vor der ersten veröffentlichten Version fertig sein: Launcher ohne diesen Schlüssel können sich nie selbst
aktualisieren. Den geheimen Schlüssel nie weitergeben und nie in einen Chat kopieren:

```bash
cd ~/DarkbotLauncher
NODE_ENV=development corepack pnpm@9.15.4 install
corepack pnpm@9.15.4 --filter launcher tauri signer generate -w ~/darkbot-update.key
```

Er fragt zweimal nach einem neuen Passwort – merken. Es entstehen zwei Dateien:

- `~/darkbot-update.key` – **geheim**. Datei und Passwort gut sichern (z. B. USB-Stick). Ist eines davon weg, bekommen
  alle installierten Launcher nie wieder Updates.
- `~/darkbot-update.key.pub` – öffentlich.

Zum Kopieren anzeigen (`echo` sorgt dafür, dass der nächste Prompt nicht am Schlüssel klebt):

```bash
cat ~/darkbot-update.key; echo
cat ~/darkbot-update.key.pub; echo
```

In GitHub: Repo → **Settings → Secrets and variables → Actions**. Geheimes kommt in den Reiter **Secrets**
(**New repository secret**), der öffentliche Schlüssel in den Reiter **Variables** (**New repository variable**):

| Reiter | Name | Inhalt |
|---|---|---|
| Secrets | `TAURI_SIGNING_PRIVATE_KEY` | kompletter Inhalt von `darkbot-update.key` |
| Secrets | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | das Passwort |
| Variables | `DBL_UPDATER_PUBKEY` | kompletter Inhalt von `darkbot-update.key.pub` |

Der Release prüft die Schlüssel als Erstes. Fehlt ein Teil, stimmt das Passwort nicht oder gehören die Schlüssel nicht
zusammen, bricht er nach etwa einer Minute mit einer Erklärung ab. Ganz ohne Schlüssel baut er trotzdem und zeigt eine
Warnung; diese Version dann nicht veröffentlichen.

### 4. Windows-Signatur

Zwei Dinge solltest du vor dem Kauf wissen:

- **Die Warnung bleibt am Anfang trotzdem.** Windows warnt auch bei signierten Programmen, bis genug Leute sie ohne
  Probleme installiert haben. Laut
  [Microsoft](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) kann das mehrere
  Wochen und Hunderte Installationen dauern, auch bei den teuren EV-Zertifikaten. Bis dahin hilft nur **Weitere
  Informationen → Trotzdem ausführen**. Was die Signatur bringt: Statt „Unbekannter Herausgeber“ steht ein geprüfter
  Name da, und das gesammelte Vertrauen kann für neue Versionen weitergelten. Ohne Signatur beginnt jede Version wieder
  bei null.
- **Dein Name wird öffentlich.** Im Zertifikat stehen dein echter, geprüfter Name und dein Ort. Jeder kann das am
  Installer ablesen. Ohne eigenen Namen geht es über die [SignPath Foundation](https://signpath.org/terms.html): Sie
  signiert Open-Source-Projekte kostenlos, verlangt dafür aber eine Open-Source-Lizenz.

Sobald du ein Code-Signing-Zertifikat hast, gibt es zwei Wege:

- **Zertifikat als PFX-Datei:** In PowerShell `[Convert]::ToBase64String([IO.File]::ReadAllBytes("zertifikat.pfx"))`
  ausführen und das Ergebnis als Secret `WINDOWS_CERTIFICATE` speichern, das Passwort als Secret
  `WINDOWS_CERTIFICATE_PASSWORD`.
- **Signierdienst in der Cloud** (heute bei den meisten günstigen Zertifikaten üblich, weil der
  Schlüssel auf einem Hardware-Token oder beim Anbieter liegt): den Befehl des Anbieters als Variable
  `WINDOWS_SIGN_COMMAND` eintragen; `%1` steht dort für die Datei. **Keine Passwörter oder Schlüssel in
  diese Variable** (Variablen sind lesbar) – Zugangsdaten gehören in das Secret `WINDOWS_SIGN_SECRET`. Damit
  Windows es einsetzt, muss der Befehl mit `cmd /c` anfangen, z. B. `cmd /c signtool … %WINDOWS_SIGN_SECRET% … %1`,
  ohne Leerzeichen innerhalb eines Arguments.

Ohne Signatur warnt die Action „Windows-Installer ist NICHT signiert“. Veröffentlichen geht trotzdem. Windows zeigt dann
beim ersten Start „Der Computer wurde durch Windows geschützt“, weiter geht es mit **Weitere Informationen → Trotzdem
ausführen**. Ob die erste Version so herauskommt oder auf ein Zertifikat wartet, entscheidest du.

macOS: Ohne Apple-Entwicklerkonto (99 $/Jahr) blockt der Mac die App beim ersten Öffnen. Dann einmal
**Systemeinstellungen → Datenschutz & Sicherheit → Dennoch öffnen**.

## Die erste Version (0.1.0)

Version und CHANGELOG sind schon eingetragen, `bump` ist dafür nicht nötig.

1. Update-Schlüssel anlegen (Abschnitt 3 oben). Ohne ihn kann sich genau diese Version nie selbst aktualisieren.
2. Den fertigen Stand hochladen (Abschnitt 2 oben). `git log -1 origin/main` muss danach seinen neuesten Commit zeigen,
   sonst baut GitHub einen alten Stand.
3. Unter **Actions** muss „CI“ grün sein. Dann den Tag setzen und hochladen. `origin/main` ist genau der Stand, den GitHub
   geprüft hat, egal welcher Zweig gerade offen ist:
   ```bash
   cd ~/DarkbotLauncher
   git fetch origin
   git tag v0.1.0 origin/main
   git push origin v0.1.0
   ```
4. Weiter bei „Jede neue Version“ ab Schritt 3. Windows warnt beim Testen: **Weitere Informationen → Trotzdem ausführen**.

Mojang hat die App freigegeben (Bescheid vom 31.12.2026). Auf **Publish** erst klicken, wenn

- du dich mit einer Version aus dem Entwurf wirklich angemeldet hast und ein Spiel startet. Das ließ sich vorher nicht
  testen. Steht beim Anmelden „Mojang lässt den Darkbot Launcher gerade nicht zu“, gilt die Freigabe noch nicht überall:
  ein paar Stunden später noch einmal versuchen.
- die Windows-Signatur geklärt ist (Abschnitt 4 oben).

## Jede neue Version

1. Den fertigen Arbeitszweig nach `main` holen. Im CHANGELOG muss unter „Unveröffentlicht“ stehen, was neu ist: Das wird
   der Text des Releases und im Launcher „Neu in dieser Version“.
   ```bash
   cd ~/DarkbotLauncher
   git switch main
   git merge --ff-only auftrag/NAME
   ```
2. Version eintragen, Tag setzen, hochladen:
   ```bash
   corepack pnpm@9.15.4 bump 0.2.0      # Version in Cargo.toml, package.json, CHANGELOG
   ~/.cargo/bin/cargo update -w          # aktualisiert Cargo.lock
   git commit -am "Version 0.2.0"
   git tag v0.2.0
   git push --atomic origin main v0.2.0
   ```
3. Unter **Actions** laufen „CI“ (die Tests) und „Release“ (ca. 20–30 Minuten: vier Builds, am Ende „Updates prüfen“).
   „Release“ wartet nicht auf die Tests. Weiter erst, wenn **beide grün** sind und bei „CI“ keine Warnung zu Windows oder
   macOS steht. Ist ein Build rot: **Re-run failed jobs**. Ist nur „Updates prüfen“ rot, steht dort, welchen Build du neu
   startest (das Symbol neben seinem Namen).
4. Unter **Releases** liegt jetzt ein **Entwurf** mit allen Installern. Einen davon herunterladen und testen.
5. **Publish release** klicken. Ab jetzt finden installierte Launcher das Update (beim Start und alle 30 Minuten), laden
   es im Hintergrund und installieren es beim Beenden oder per „Jetzt neu starten“.
6. Den Download auf der Webseite eintragen (nächster Abschnitt).

Etwas stimmt nicht? Das Release löschen und sofort eine korrigierte Version (z. B. 0.2.1) nachschieben. Launcher, die die
kaputte Version schon heruntergeladen haben, installieren sie sonst beim nächsten Beenden.

**Vorabversion** zum Testen: `0.3.0-1`, `0.3.0-2` … (nach dem Bindestrich nur eine Zahl, sonst baut Windows keinen
Installer). GitHub markiert sie als „Pre-release“. Installierte Launcher bekommen sie noch nicht von selbst.

Hinweis Linux (`.deb`): Das Update fragt beim Beenden einmal nach dem Passwort (Systempaket).
Beim AppImage ist das nicht nötig.

## Download auf deiner Webseite

<https://dark-bot.eu/launcher> baut die Download-Knöpfe aus einer kleinen Datei. Dieser Befehl trägt dort die neueste
veröffentlichte Version ein, mit Größe und Prüfsumme (`WEBSEITE` = Ordner der Webseite auf dem Server):

```bash
cd ~/DarkbotLauncher
node scripts/website.mjs WEBSEITE/db/launcher.json
```

Beim allerersten Mal muss die Seite vorher einmal umgestellt werden: Bis dahin zeigt sie nur Downloads von dark-bot.eu
an, mit GitHub-Adressen bliebe der Bereich leer. Der Befehl merkt das und bricht dann ab. Das Umstellen macht
`launcher-seite.py` (liegt auf dem Server im Auftrag „launcher-lizenzen“ unter `webseite/`, mit `LIESMICH.md`): ohne
Zusatz zeigt es nur, was es ändern würde, erst mit `--machen` ändert es etwas.

Die Installer selbst bleiben bei GitHub. Wer einen herunterlädt, zeigt GitHub dabei seine IP-Adresse. Das gehört in die
Datenschutzerklärung der Webseite.

## Was die Builds sind

| System | Datei | Hinweis |
|---|---|---|
| Windows | `Darkbot.Launcher_<v>_x64-setup.exe` (und `.msi`) | GitHub macht aus Leerzeichen Punkte |
| macOS Apple Silicon | `Darkbot.Launcher_<v>_aarch64.dmg` | |
| macOS Intel | `Darkbot.Launcher_<v>_x64.dmg` | |
| Linux | `Darkbot.Launcher_<v>_amd64.AppImage` und `.deb` | |
| Updates | `latest.json`, `*.sig`, `*.tar.gz` | nur mit Update-Schlüssel |

## Vorher auf dem eigenen Rechner prüfen

- `scripts/dev/cross-check.sh` prüft den Rust-Code unter Linux auch für Windows und macOS. So fallen Fehler schon vor dem
  Hochladen auf. Gebaut wird dabei nichts Lauffähiges.
- Ein echtes Linux-Paket ohne GitHub:
  ```bash
  PKG_CONFIG=$PWD/scripts/dev/pkg-config PATH=$PWD/scripts/dev:$HOME/.cargo/bin:$PATH corepack pnpm@9.15.4 --filter launcher tauri build --bundles deb
  ```
  `scripts/dev` ersetzt `pkg-config` und `pnpm`, falls sie auf dem Rechner fehlen.
- Neue oder aktualisierte Bausteine: `node scripts/licenses.mjs` erneuert die Liste der Lizenzen, die im Launcher unter
  Einstellungen → Über und Rechtliches steht. Bei einer Lizenz, die dort nicht vorgesehen ist, bricht es ab. „CI“ prüft beides mit.
- GitHub baut mit genau einer Rust-Version (`toolchain: 1.101.0` in beiden Workflows), weil neue Versionen oft neue
  Warnungen bringen und Warnungen hier als Fehler zählen. Erst lokal mit der neuen Version testen, dann dort anheben.
