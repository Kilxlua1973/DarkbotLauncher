# Modloader (Phase 2)

Stand: Fabric und Quilt gehen. Forge und NeoForge kommen in einem späteren Schritt (sie brauchen
ein eigenes Installationsprogramm mit „Prozessoren“, das ist deutlich aufwendiger).

## Für Spieler

- **Instanz anlegen** → „Modloader“: *Keiner (Vanilla)*, *Fabric* oder *Quilt*.
- Danach erscheint „Loader-Version“. Vorgewählt ist die **neueste stabile** Version, Betas sind markiert.
- Gibt es den Loader für die gewählte Minecraft-Version nicht, steht das unter dem Formular und
  „Instanz anlegen“ bleibt aus.
- Beim Anlegen wird alles geladen: Minecraft, Loader, Java. „Installieren / Reparieren“ bei einer
  Instanz lädt ebenfalls alles, was fehlt oder kaputt ist.
- **Instanz-Einstellungen**: Modloader (Vanilla/Fabric/Quilt) und Loader-Version lassen sich ändern.
  - Anderer Loader: vorgewählt ist dessen neueste stabile Version (Fabric und Quilt haben teils gleiche
    Versionsnummern, die alte Nummer wird darum nicht übernommen).
  - Neue Minecraft-Version: die bisherige Loader-Version bleibt, wenn es sie dafür gibt, sonst die neueste stabile.
  - Gespeichert wird ein geänderter Loader erst, wenn die Liste für diese Minecraft-Version da ist.
    Ein unveränderter Loader blockiert nie das Speichern anderer Felder.
  - Danach einmal „Installieren / Reparieren“ (kommt beim Start von selbst als Hinweis, auch bei einer
    kaputten Versionsdatei).
- Aus anderen Launchern übernommene Fabric/Quilt-Instanzen starten jetzt auch (Forge und Co. noch nicht;
  das steht beim Import dabei).
- Mods selbst kommen in den Ordner `mods/` der Instanz („Ordner öffnen“). Eine Mod-Suche kommt später.

## Ablauf (technisch)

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

## Erlaubte Server

Mojang wie bisher, zusätzlich genau diese (nur HTTPS, keine Weiterleitungen anderswohin):
`meta.fabricmc.net`, `maven.fabricmc.net`, `meta.quiltmc.org`, `maven.quiltmc.org`.

## Fehlercodes

| Code | Bedeutung |
|---|---|
| `network` | Keine Verbindung zum Loader-Server |
| `LOADER_FAILED` | Server-Fehler, unverständliche Antwort oder keine gültige `.sha1`-Datei |
| `LAUNCH_IO` | Profil ließ sich nicht speichern (z. B. Platte voll) |
| `LOADER_UNSAFE` | Antwort abgelehnt (anderes Profil, unsicherer Pfad, fremder Server) |
| `LOADER_NOT_AVAILABLE` | Diese Loader-Version gibt es für die Minecraft-Version nicht |
| `LOADER_UNSUPPORTED` | Forge, NeoForge, OptiFine … (noch nicht) |

Alle Codes haben deutsche und englische Texte in der Oberfläche (auch beim Installieren). Bei den
allgemeinen Codes `error` und `network` steht hinter dem übersetzten Text Rusts Meldung mit der Ursache
(Datei, Server, HTTP-Status).

## Getestet

- `cargo test -p dbl-loaders`: Versionslisten (Sortierung, Beta-Erkennung, unsichere Einträge), Profil mit
  Prüfsummen aus `.sha1`, abgelehnte Profile, Abbruch – gegen einen nachgebauten Server.
- `cargo test -p dbl-download`: Zusammenführen, Installation Basis + Loader, verschachtelte/falsche
  Profile, Bibliothek ohne Prüfsumme wird nicht geladen.
- `cargo test -p dbl-launch`: Startbefehl einer Fabric-Version (Hauptklasse, Klassenpfad, Argumente).
- **Echt** (30.12.2026, `cargo test -p dbl-loaders --test online -- --ignored`): Fabric 0.20.1 und
  Quilt 0.30.2 für Minecraft 1.21.4 sowie Fabric `0.10.6+build.214` für 1.14.4 – Profil geladen, mit der
  echten Mojang-Versionsdatei zusammengeführt, Download-Plan für Windows, macOS und Linux vollständig mit
  Prüfsummen und nur erlaubten Servern; die Prüfsumme des Loader-Jars aus der `.sha1`-Datei stimmt mit der
  echten Datei überein. Für 1.5.2 kommt eine leere Liste, für `1.14 Pre-Release 5` (kodiert) die Fabric-Liste,
  eine unpassende Loader-Version gibt `LOADER_NOT_AVAILABLE`.
- **Nicht getestet**: ein echter Spielstart mit Fabric/Quilt (die VM hat keinen Bildschirm).
