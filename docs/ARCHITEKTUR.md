# Architektur – Darkbot Launcher

Stand: 25.12.2026, mit Mexify abgestimmt. DarkBot-Konto ergänzt am 30.12.2026.

## Überblick

```
React-Oberfläche (nur Anzeige)
   ⇅ Tauri-Befehle und -Ereignisse (feste Typen)
Rust-Kern: auth · darkbot · download · java · launch · instances · mods · security · updater …
   ⇅ HTTPS
Mojang/Microsoft · Modrinth · Adoptium · DarkBot-API (dark-bot.eu)
```

## Entscheidungen

| Entscheidung | Warum |
|---|---|
| Rust-Module als eigene Crates (`crates/dbl-*`), Tauri nur als Hülle | Mit `cargo test` prüfbar, ohne Fenster und Systembibliotheken. |
| Kein eigenes Backend, keine eigene Datenbank: Der Launcher ist ein weiteres Gerät des vorhandenen DarkBot-Kontos | Dieselbe API wie die DarkBot-App. Ein Konto, eine Geräteliste, ein Ort für alle Regeln ([KONTO.md](KONTO.md)). |
| Typen einmal in Rust, später per tauri-specta nach TypeScript | Oberfläche und Kern laufen nicht auseinander. |
| Instanz als `instance.json` im eigenen Ordner, SQLite nur für Statistik, Hashes und Cache | Lesbar, leicht zu exportieren, portabler Modus ohne Sonderfälle. |
| Gemeinsamer Speicher `store/<sha1>` + Hardlinks (Kopie als Ersatz) | Symlinks brauchen unter Windows Adminrechte. Jede Datei liegt nur einmal auf der Platte. |
| Java zuerst aus Mojangs eigenen Laufzeiten, Adoptium (Eclipse Temurin) als Ersatz | Offiziell und genau passend zur Spielversion. |
| Tokens nur in der Keychain (`de.darkbot.launcher`, `<id>:msa-refresh`, `<id>:mc-access`, `<id>:darkbot-refresh`) | Keine Zugangsdaten in Dateien. |
| Rollen vergibt und prüft nur die DarkBot-API, auch wer Owner ist | Der Launcher zeigt nur an, was der Server gerade bestätigt hat, und speichert die Rolle nicht. |
| Eingebaute Themes als JSON in `resources/themes/`, gelesen von Rust **und** Oberfläche | Eine einzige Quelle. Teilen als `.json` funktioniert genauso. |
| Paketversionen: neueste stabile, die mindestens 14 Tage alt ist, exakt festgelegt | Schutz vor frisch untergeschobenen Paketen. |
| TLS: rustls mit aws-lc, nur HTTPS | Kein OpenSSL nötig, Post-Quanten-Schlüsseltausch. `ring` wäre leichter zu bauen, ist in rustls aber als veraltet markiert. |
| Login im Systembrowser + PKCE + Loopback (RFC 8252), kein eingebettetes Webfenster | Der Launcher sieht nie das Microsoft-Passwort. Passwortmanager und 2FA funktionieren wie gewohnt. |
| Tokens verlassen den Rust-Kern nie | Die Oberfläche bekommt nur Metadaten. Ein Fehler im Web-Teil kann keine Tokens abgreifen. |
| Icons pixelgenau selbst erzeugt (`branding/scripts`), nicht über `tauri icon` | `tauri icon` zeichnet beim Verkleinern weich, kleine Icons würden matschig. |

## Ordner

```
apps/launcher/        Tauri-App: src/ (React), src-tauri/ (Rust-Hülle)
crates/dbl-core/      gemeinsame Typen: Branding, Pfade, Instanz, Account, Einstellungen, Theme, Rolle
crates/dbl-auth/      Microsoft-/Minecraft-Login, Konten, Tokens (docs/auth.md)
crates/dbl-darkbot/   DarkBot-Konto: Anmeldung, Sitzung, Geräte, Bots, Meldungen (docs/KONTO.md)
crates/dbl-download/  Versionen und Download-Motor (docs/DOWNLOADS.md)
crates/dbl-java/      Java: Mojang-Laufzeiten, Adoptium als Ersatz, Prüfen, Suchen (docs/JAVA.md)
crates/dbl-instances/ Instanzen auf der Platte: anlegen, auflisten, speichern, löschen (docs/START.md)
crates/dbl-content/   Inhalt eines Profils, Modrinth, .mrpack (docs/PROFILE.md)
crates/dbl-import/    Instanzen anderer Launcher finden und lesen (docs/IMPORT.md)
crates/dbl-launch/    Spielstart: Startbefehl, Natives, Prozess, Live-Log, Crash-Analyse, mclo.gs (docs/START.md)
crates/dbl-loaders/   Modloader: Fabric, Quilt, Forge, NeoForge (docs/LOADER.md)
resources/themes/     eingebaute Themes (darkbot, hell, amoled, nether, end, ozean, wald; „system“ folgt dem OS)
branding/             logo.svg (vorgegeben, unverändert), scripts/ (Erzeugung + Tests), out/ (erzeugt)
companion-mod/        Fabric-Mod (Phase 3)
docs/                 diese Datei
```

Datenordner `.darkbot-launcher/` (im Home, oder neben der .exe, wenn dort `portable.txt` liegt):
`launcher.db`, `settings.json`, `accounts.json`, `darkbot.json`, `store/`, `assets/`, `versions/`, `java/`, `instances/<id>/`, `themes/`, `logs/`, `cache/`, `backups/`.

## Datenmodell

Siehe `crates/dbl-core/src/`: `instance.rs`, `account.rs`, `settings.rs`, `theme.rs`, `role.rs`, `paths.rs`. Das DarkBot-Konto steht in
`crates/dbl-darkbot/src/file.rs`.
Jede Datei hat ein `format`-Feld. Neuere Formate werden abgelehnt (mit Hinweis „Launcher aktualisieren“), statt sie falsch zu lesen.
