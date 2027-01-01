# Darkbot Launcher

Ein moderner Launcher für Minecraft: Java Edition. Schnell, schön, sicher und leicht zu bedienen.
Tauri 2 (Rust) + React + TypeScript + Tailwind.

> Kein offizielles Minecraft-Produkt. Nicht von Mojang oder Microsoft genehmigt oder mit ihnen verbunden.
> (Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.) Kontakt: <https://dark-bot.eu>

## Stand

Login mit Microsoft, Versionen und Downloads, Java automatisch, Spielstart mit Live-Log und Crash-Analyse, Import aus
anderen Launchern, Tray und Schnellstart, Auto-Updater, Installer über GitHub Actions. Profile mit Gruppen, Mods und
Modpaketen von Modrinth und den Modloadern Fabric, Quilt, Forge und NeoForge. Skins, Capes und ein eigenes Menü im Spiel.
Mit dem DarkBot-Konto: Status, Bots, Meldungen und Geräte auf einer eigenen Seite.
Was neu ist: [CHANGELOG.md](CHANGELOG.md).

| Doku | Inhalt |
|---|---|
| [docs/ARCHITEKTUR.md](docs/ARCHITEKTUR.md) | Aufbau, Bausteine, Datenordner |
| [docs/auth.md](docs/auth.md) | Microsoft-Login, Tokens, Keychain |
| [docs/KONTO.md](docs/KONTO.md) | DarkBot-Konto: Anmeldung, was gespeichert und gesendet wird |
| [docs/DOWNLOADS.md](docs/DOWNLOADS.md) | Versionen und Download-Motor |
| [docs/JAVA.md](docs/JAVA.md) | Java-Laufzeiten |
| [docs/START.md](docs/START.md) | Instanzen, Spielstart, Log, Crash-Analyse, Tray, Export/Import |
| [docs/PROFILE.md](docs/PROFILE.md) | Profile, Gruppen, Mods von Modrinth, Modpacks, Skins |
| [docs/IMPORT.md](docs/IMPORT.md) | Instanzen aus anderen Launchern übernehmen |
| [docs/LOADER.md](docs/LOADER.md) | Modloader: Fabric, Quilt, Forge und NeoForge |
| [companion-mod/README.md](companion-mod/README.md) | Das Menü im Spiel |
| [docs/RELEASE.md](docs/RELEASE.md) | **Veröffentlichen:** GitHub, Schlüssel, Signatur, neue Version, Download-Knopf |

## Einrichtung

Voraussetzungen: Rust (über rustup), Node.js 22, pnpm 9 (`corepack pnpm@9.15.4`).
Für die Desktop-App unter Linux (Debian, Ubuntu) zusätzlich:
`build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`.

```bash
pnpm install                 # Pakete (bei gesetztem NODE_ENV=production: NODE_ENV=development pnpm install)
cargo test                   # Rust-Kernbausteine
pnpm test                    # Branding-, Skript- und Oberflächen-Tests
pnpm --filter launcher dev   # Oberfläche im Browser: http://127.0.0.1:1420
pnpm --filter launcher tauri dev   # echte Desktop-App (braucht die Systembibliotheken)
pnpm branding                # Icons, Tray, Favicon, Installerbilder aus branding/logo.svg neu erzeugen
```

Wer eine eigene Version baut und verteilt, muss eine eigene Azure-App-Kennung eintragen (`CLIENT_ID` in
`crates/dbl-auth/src/config.rs`).

## Ordner

| Ordner | Inhalt |
|---|---|
| `apps/launcher` | Tauri-App (Oberfläche in `src/`, Rust-Hülle in `src-tauri/`) |
| `crates/dbl-core` | gemeinsame Typen und Regeln (Instanzen, Accounts, Einstellungen, Themes, Rollen) |
| `crates/dbl-auth` | Microsoft-/Minecraft-Login, Konten, Tokens |
| `crates/dbl-darkbot` | DarkBot-Konto: Anmeldung, Sitzung, Geräte, Bots, Meldungen |
| `crates/dbl-download` | Versionen, Download-Motor |
| `crates/dbl-java` | Java-Laufzeiten (Mojang, Adoptium) |
| `crates/dbl-instances` | Instanzen auf der Platte, Export/Import |
| `crates/dbl-content` | Mods, Pakete, Welten und Bilder eines Profils, Modrinth, `.mrpack` |
| `crates/dbl-import` | Instanzen anderer Launcher finden und lesen |
| `crates/dbl-launch` | Startbefehl, Spielprozess, Log, Crash-Analyse |
| `crates/dbl-loaders` | Modloader: Fabric und Quilt (geprüfte Profile), Forge und NeoForge (ihre Installer) |
| `companion-mod` | das Menü im Spiel, eine Fabric-Mod je Minecraft-Version |
| `.github/workflows` | CI (Tests bei jedem Push) und Release (Installer bei Tag `v…`) |
| `scripts` | `bump-version.mjs` für neue Versionen, Hilfen für den Release, `dev/` für Prüfungen auf dem eigenen Rechner |
| `resources/themes` | eingebaute Themes als JSON |
| `branding` | Logo (vorgegeben) und Erzeugung aller Grafiken |
| `docs` | Architektur und Entscheidungen |
