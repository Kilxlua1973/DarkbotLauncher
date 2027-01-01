# Modloader (Phase 2)

Stand: Fabric, Quilt, Forge und NeoForge gehen. Forge und NeoForge kommen als Installationsprogramm; was es
täte, macht der Launcher selbst (siehe „Forge und NeoForge“).

## Für Spieler

- **Instanz anlegen** → „Modloader“: *Keiner (Vanilla)*, *Fabric*, *Quilt*, *Forge* oder *NeoForge*.
- Danach erscheint „Loader-Version“. Vorgewählt ist die **neueste stabile** Version, Betas sind markiert.
- Gibt es den Loader für die gewählte Minecraft-Version nicht, steht das unter dem Formular und
  „Instanz anlegen“ bleibt aus.
- Beim Anlegen wird alles geladen: Minecraft, Loader, Java. „Installieren / Reparieren“ bei einer
  Instanz lädt ebenfalls alles, was fehlt oder kaputt ist.
- **Instanz-Einstellungen**: Modloader und Loader-Version lassen sich ändern.
  - Anderer Loader: vorgewählt ist dessen neueste stabile Version (Fabric und Quilt haben teils gleiche
    Versionsnummern, die alte Nummer wird darum nicht übernommen).
  - Neue Minecraft-Version: die bisherige Loader-Version bleibt, wenn es sie dafür gibt, sonst die neueste stabile.
  - Gespeichert wird ein geänderter Loader erst, wenn die Liste für diese Minecraft-Version da ist.
    Ein unveränderter Loader blockiert nie das Speichern anderer Felder.
  - Danach einmal „Installieren / Reparieren“ (kommt beim Start von selbst als Hinweis, auch bei einer
    kaputten Versionsdatei).
- Aus anderen Launchern übernommene Instanzen mit Fabric, Quilt, Forge und NeoForge starten auch
  (OptiFine, LiteLoader und Legacy Fabric noch nicht; das steht beim Import dabei).
- Mods selbst kommen in den Ordner `mods/` der Instanz („Ordner öffnen“). Eine Mod-Suche kommt später.

## Ablauf bei Fabric und Quilt (technisch)

1. **Versionsliste** vom offiziellen Server des Loaders:
   - Fabric: `https://meta.fabricmc.net/v2/versions/loader/<minecraft>`
   - Quilt: `https://meta.quiltmc.org/v3/versions/loader/<minecraft>`
   - Die Liste wird hier sortiert (Quilt liefert sie unsortiert). „Stabil“ heißt: kein `-beta`/`-rc` im
     Namen. Fabrics eigenes Feld `stable` markiert nur die allerneueste Version und wird nicht benutzt.
     Alte Fabric-Versionen heißen z. B. `0.10.6+build.214`; `+` ist in Versions-Ordnern erlaubt.
   - Gibt es für die Minecraft-Version keinen Loader, antwortet Fabric mit 400 und Quilt mit 404: das wird
     zu einer leeren Liste („gibt es für … nicht“), nicht zu einem Fehler. Fabrics 404 heißt „unbekannte
     Adresse“ und bleibt ein Fehler.
   - Versionsnamen werden in der Adresse kodiert (`1.14 Pre-Release 5` → `1.14%20Pre-Release%205`).
2. **Profil** (`…/profile/json`): eine Versionsdatei mit `inheritsFrom: <minecraft>`, eigener Hauptklasse,
   eigenen Bibliotheken (Maven-Name + Repository-Adresse) und zusätzlichen Argumenten.
   - Geprüft wird: Id passt (`fabric-loader-<v>-<mc>`, `quilt-loader-<v>-<mc>`), `inheritsFrom` ist die
     gewählte Minecraft-Version, jeder Bibliotheksname ergibt einen sicheren Pfad, jede Adresse liegt auf
     einem erlaubten Server.
   - Fehlt einer Bibliothek die Prüfsumme (bei Fabric/Quilt üblich), wird sie aus der `.sha1`-Datei des
     Repositorys geholt. **Ohne Prüfsumme wird nichts geladen.**
   - Gespeichert als `versions/<id>/<id>.json` (atomar). Ist es schon da und besteht dieselben Prüfungen
     (mit Prüfsumme für jede Bibliothek), wird nichts mehr geladen; sonst wird es neu geholt.
   - Antwortet der Server auf das Profil mit 400/404, gibt es diese Loader-Version für die Minecraft-Version
     nicht (`LOADER_NOT_AVAILABLE`).
3. **Installieren**: zuerst die Minecraft-Version komplett (wie Vanilla), dann die Loader-Bibliotheken
   nach `libraries/` – mit Prüfsumme, parallel, fortsetzbar, abbrechbar wie alle Downloads. Dateien, die
   schon die Minecraft-Installation geprüft hat (gleicher Pfad und gleiche Prüfsumme), werden nicht ein
   zweites Mal geprüft. Kommt eine Loader-Datei mit falscher Prüfsumme an, wird das gespeicherte Profil
   gelöscht und beim nächsten Versuch neu geholt (Fehler bei Minecraft-Dateien lassen das Profil in Ruhe).
4. **Start**: Profil und Minecraft-Version werden zusammengeführt (`read_merged`):
   - Hauptklasse vom Loader, seine Bibliotheken zuerst; doppelte Bibliotheken (gleiche Gruppe + Name,
     auch in anderer Version) nimmt der Loader.
   - JVM- und Spiel-Argumente werden angehängt; alte Versionen (nur `minecraftArguments`, vor 1.13) behalten
     ihre, die JVM-Argumente des Loaders (`-DFabricMcEmu`) fallen dort weg. Fabric und Quilt gibt es offiziell
     erst ab 1.14, das betrifft sie praktisch nicht.
   - Gestartet wird das Spiel-Jar der Minecraft-Version (`versions/<mc>/<mc>.jar`).
   - Nur eine Ebene: ein Profil, dessen Basis selbst wieder erbt, wird abgelehnt.

## Forge und NeoForge

Beide veröffentlichen keine fertige Versionsdatei, sondern ein Installationsprogramm (Jar). Der Launcher startet
es nie. Er lädt es mit Prüfsumme, liest darin nach, was zu tun ist, und tut das selbst
(`crates/dbl-loaders/src/`: `lists.rs`, `install.rs`, `recipe.rs`, `steps.rs`).

1. **Versionsliste** (eine Datei für alle Minecraft-Versionen, bleibt zehn Minuten im Speicher):
   - Forge: `https://files.minecraftforge.net/net/minecraftforge/forge/maven-metadata.json`, dazu
     `promotions_slim.json` für die empfohlene Version (Feld `recommended`; fehlt die Datei, fehlt nur das).
     Gezeigt wird die Nummer (`47.4.32`), geladen der volle Name (`1.20.1-47.4.32`, bei alten Versionen mit
     Anhängsel: `1.7.10-10.13.4.1614-1.7.10`). „Stabil“ ist alles außer Versuchszweigen (`-new`, `-failtests` …).
   - NeoForge: `https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge`. Die Minecraft-
     Version steckt in der Nummer: `21.1.x` → 1.21.1, `21.0.x` → 1.21, `26.4.1.x` → 26.4.1, `26.3.0.x` → 26.3.
     `-beta`/`-alpha` ist nicht stabil. Für 1.20.1 gibt es dort nichts, dafür ist Forge da.
2. **Installer** von `maven.minecraftforge.net` oder `maven.neoforged.net`, nur mit Prüfsumme. Die steht dort in einer
   `.sha256`- und einer `.sha1`-Datei (gibt es beide, müssen beide stimmen) und kommt als Erstes: Gibt es die Version
   nicht, fällt das auf, bevor etwas Großes lädt. Danach kommen Minecraft und Java, erst dann der Installer.
3. **Bibliotheken** mit Prüfsumme nach `libraries/`. Manche liegen im Installer (`maven/…`) und kommen von dort.
   Beim alten Format (bis 1.12.2-14.23.5.2847) stehen oft keine Prüfsummen dabei; dann gilt die `.sha1`-Datei des
   Servers. Alte Adressen (`http://files.minecraftforge.net/maven/`) werden zu `https://maven.minecraftforge.net/`.
4. **Schritte** („Prozessoren“): kleine Java-Programme, die aus dem Minecraft-Jar das von Forge machen. Sie laufen
   mit dem Java des Spiels, ohne Shell und ohne Fenster.
   - Nur die für den Client. Was ein Schritt schon einmal richtig gemacht hat, macht er nicht noch einmal. Gilt auch
     zwischen zwei Forge-Versionen, aber nur mit demselben Werkzeug und denselben Zutaten: Forge 1.18.2 vor und nach
     40.2.3 und NeoForge 1.21.8 vor und nach 21.8.21 machen aus Minecraft verschiedene Klassen.
   - Alles entsteht in einem Arbeitsordner unter `cache/loaders/`. Erst wenn alle Schritte fertig sind und die
     Prüfsummen stimmen, kommen die Dateien nach `libraries/`. Ist dort schon eine richtige, bleibt sie (ein laufendes
     Spiel benutzt sie vielleicht).
   - Nennt der Installer keine Prüfsumme, liegt die der gemachten Datei daneben (`<datei>.sha1`), dazu, womit sie
     gemacht wurde.
   - Hat ein gemachtes Jar eine andere Prüfsumme als angekündigt, ist aber vollständig lesbar, gilt es trotzdem: Java
     packt unter Linux mit der zlib des Systems, und zlib-ng packt denselben Inhalt anders.
   - Mojangs Liste der Klassennamen (`DOWNLOAD_MOJMAPS`) lädt der Launcher selbst, mit Prüfsumme. Bei Forge für 1.20.3
     bis 1.21.11 lädt sie das Werkzeug von Forge (`--sanitize`); dort ist die Prüfsumme des Ergebnisses angekündigt.
   - Ausgabe aller Schritte: `logs/loader/<id>.log`. Höchstens 20 Minuten je Schritt; „Abbrechen“ beendet ihn.
5. **Versionsdatei** zuletzt, als `versions/<id>/<id>.json` mit `inheritsFrom`: `1.20.1-forge-47.4.32`,
   `neoforge-21.1.269`. Das Feld `loaderFiles` (nur bei uns) nennt alles, was außerdem da sein muss. Fehlt beim Start
   etwas davon, heißt es „nicht vollständig“, und „Installieren / Reparieren“ holt es zurück: Geladenes ganz normal,
   Gemachtes mit dem Installer.

Zwei Launcher zugleich: Einer wartet, bis der andere fertig ist. Nach einem Abbruch geht es beim nächsten Mal weiter.

Beim **Start** ist zweierlei anders als bei Mojangs Launcher:
- Der Name des Minecraft-Jars kommt zusätzlich in `-DignoreList`: Forge erwartet dort eines, das wie seine Version heißt.
- Forge ab Minecraft 1.20.3 sagt nicht mehr, wo die Bibliotheken liegen, und die ersten Versionen davon (49.0) suchen sie
  im Spielordner. `-DlibraryDirectory` steht darum immer in der gespeicherten Versionsdatei.

Forge mit eigenen Log-Einstellungen (`"logging": {}`) behält sie, außer mit einem alten log4j; dann bleiben Mojangs
(wegen der Lücke CVE-2021-44228).

**Geht nicht:**
- Forge für Minecraft vor 1.7.10 (nicht gebaut).
- Die ersten Forge-Versionen für 1.7.10 (vor 10.13.1.1210): Sie brechen mit Mojangs Java 8 gleich beim Start ab. Beides
  steht nicht in der Liste.
- Forge ab Minecraft 1.20.3 unter Linux und macOS, wenn im Pfad des Launcher-Ordners Umlaute oder andere Sonderzeichen
  stehen („Bad escape“, ein Fehler in Java, den Forge auslöst). Leerzeichen gehen, und der Spielordner darf heißen,
  wie er will. Unter Linux lädt außerdem LWJGL 3.2 (Minecraft 1.14 bis 1.18) seine Dateien aus so einem Pfad nicht,
  auch ohne Modloader.

## Erlaubte Server

Mojang wie bisher, zusätzlich genau diese (nur HTTPS, keine Weiterleitungen anderswohin):
`meta.fabricmc.net`, `maven.fabricmc.net`, `meta.quiltmc.org`, `maven.quiltmc.org`, `files.minecraftforge.net`,
`maven.minecraftforge.net`, `maven.neoforged.net`.

## Fehlercodes

| Code | Bedeutung |
|---|---|
| `network` | Keine Verbindung zum Loader-Server |
| `LOADER_FAILED` | Server-Fehler, unverständliche Antwort oder keine gültige `.sha1`-Datei |
| `LAUNCH_IO` | Profil ließ sich nicht speichern (z. B. Platte voll) |
| `LOADER_UNSAFE` | Antwort abgelehnt (anderes Profil, unsicherer Pfad, fremder Server) |
| `LOADER_NOT_AVAILABLE` | Diese Loader-Version gibt es für die Minecraft-Version nicht |
| `LOADER_INSTALL_FAILED` | Forge/NeoForge: ein Schritt ist gescheitert oder sein Ergebnis stimmt nicht (`logs/loader/`) |
| `LOADER_UNSUPPORTED` | OptiFine, LiteLoader, Legacy Fabric (noch nicht) |

Alle Codes haben deutsche und englische Texte in der Oberfläche (auch beim Installieren). Bei den
allgemeinen Codes `error` und `network` steht hinter dem übersetzten Text Rusts Meldung mit der Ursache
(Datei, Server, HTTP-Status).

## Getestet

- `cargo test -p dbl-loaders`: Versionslisten (Sortierung, Beta-Erkennung, unsichere Einträge), Profil mit
  Prüfsummen aus `.sha1`, abgelehnte Profile, Abbruch – gegen einen nachgebauten Server. Forge und NeoForge mit
  winzigen nachgebauten Installern in beiden Formaten und einem Schein-Java: Schritte, Reparieren, falsche Prüfsumme,
  gescheiterter Schritt, Pfade nach außen, Abbruch mitten in einem Schritt, zwei Launcher zugleich.
- `cargo test -p dbl-download`: Zusammenführen, Installation Basis + Loader, verschachtelte/falsche
  Profile, Bibliothek ohne Prüfsumme wird nicht geladen.
- `cargo test -p dbl-launch`: Startbefehl einer Fabric-Version (Hauptklasse, Klassenpfad, Argumente).
- **Echt** (30.12.2026, `cargo test -p dbl-loaders --test online -- --ignored`): Fabric 0.20.1 und
  Quilt 0.30.2 für Minecraft 1.21.4 sowie Fabric `0.10.6+build.214` für 1.14.4 – Profil geladen, mit der
  echten Mojang-Versionsdatei zusammengeführt, Download-Plan für Windows, macOS und Linux vollständig mit
  Prüfsummen und nur erlaubten Servern; die Prüfsumme des Loader-Jars aus der `.sha1`-Datei stimmt mit der
  echten Datei überein. Für 1.5.2 kommt eine leere Liste, für `1.14 Pre-Release 5` (kodiert) die Fabric-Liste,
  eine unpassende Loader-Version gibt `LOADER_NOT_AVAILABLE`.
- **Echt, Forge und NeoForge** (31.12.2026, Linux, `cargo test -p dbl-loaders --test real_installers -- --ignored`, die
  Versionen nennt `DBL_FORGE_VERSIONS`): für jede fertige Minecraft-Version, für die es sie gibt (Forge 58, von 1.7.10 bis
  26.4.1; NeoForge 24, von 1.20.2 bis 26.4.1), die empfohlene oder neueste Loader-Version. Eingerichtet mit dem echten
  Installer und Mojangs Java, dann einmal gestartet. Alle liefen, bis Minecraft sein Fenster öffnen wollte; weiter geht
  es ohne Bildschirm nicht. 1.12.2 mit allen Dateien, die anderen ohne Töne und Sprachen. Dazu einzelne ältere
  Loader-Versionen; zwei davon starten durch eigene Fehler nicht (1.14.2-26.0.0 und 1.14.4-28.0.1).
- **Nicht getestet**: das Spiel selbst mit einem Modloader (die VM hat keinen Bildschirm), Forge und NeoForge unter
  Windows und macOS.
