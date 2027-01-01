# Spielstart & Logs – so startet Minecraft

## Instanzen (`dbl-instances`)

```
instances/<uuid>/instance.json   Einstellungen (Format: dbl_core::instance)
instances/<uuid>/.minecraft/     Spielordner (Welten, options.txt, später Mods)
instances/<uuid>/natives/        native Bibliotheken, bei jedem Start frisch entpackt
logs/game/<uuid>/<zeit>-<nr>.log Spiel-Logs, die neuesten 10 bleiben
```

- Anlegen: Name + Version; die Spieldateien werden gleich danach geladen („Installieren / Reparieren“).
- Löschen verschiebt den Ordner nach `backups/deleted/<uuid>-<zeit>` (zurückholbar). Ein verknüpfter externer
  `.minecraft`-Ordner wird nie angefasst.
- Eine kaputte `instance.json` wird nicht versteckt: die Liste zählt sie als „konnte nicht gelesen werden“.
- Der Ordnername (UUID) entscheidet, welche Instanz es ist; eine kopierte `instance.json` mit fremder ID wird abgelehnt.

## Ablauf „Spielen“ (`game_launch`)

1. Instanz laden. Vanilla startet die Minecraft-Version, Fabric, Quilt, Forge und NeoForge ihre Versionsdatei zusammen mit ihr (`docs/LOADER.md`); andere Loader noch nicht (klare Meldung).
2. Versionsdatei lesen und prüfen, dass **jede** Datei da ist (Classpath, Natives, Dateien des Modloaders, Asset-Index). Fehlt etwas:
   „nicht vollständig installiert“ mit Knopf „Installieren / Reparieren“.
3. Java: „Automatisch“ = passendes Java (Modul 4; ohne Internet das installierte). Eigener Pfad: nur `java`/`javaw(.exe)`,
   wird einmal gestartet; passt es nicht → Fehler `LAUNCH_WRONG_JAVA`.
4. Konto: festes Konto der Instanz oder das aktive. Ohne Internet nur ein früher online geprüftes Konto (Offline-Start,
   Hinweis im Log-Fenster: Server und Realms gehen dann nicht). Kein Cracked-Modus.
5. Natives alter Versionen entpacken (ohne `META-INF/`, nichts außerhalb des Ordners). Alte Asset-Ordner:
   Index `legacy` → `assets/virtual/<id>`, `pre-1.6` → Kopien nach `<spiel>/resources`.
6. Startbefehl bauen (`dbl_launch::args::build`), Spiel starten, Log live ins Fenster.

Während der Java-Phase („Automatisch“) wird die Download-Sperre gehalten: kein „Installieren“ und kein zweiter Start
schreibt gleichzeitig in denselben Java-Ordner; ein zweiter Start wartet dort (abbrechbar). „Spielen“ ist in der
Oberfläche gesperrt, solange ein Download läuft. Fehlt auf Apple Silicon Rosetta 2, kommt ein eigener Hinweis
(`ROSETTA_MISSING`) mit dem Befehl zum Installieren. „Abbrechen“ wirkt auch während Java geladen wird. Ein Fehler der
Vorbereitung kommt zusätzlich als `game-exited` mit `error`, damit das Fenster nie auf „Wird vorbereitet“ hängen bleibt.
Eigenes Java: neue Versionen brauchen mindestens ihre Java-Version; nur Versionen vor 1.13 verlangen genau Java 8.

## Startbefehl

- Reihenfolge: `-Xms/-Xmx`, eigene JVM-Argumente der Instanz (dürfen den Speicher ändern),
  `-Dlog4j2.formatMsgNoLookups=true` (danach, damit sie den Schutz nicht aufheben), JVM-Argumente der Version (alte
  Versionen: klassische Standardwerte), Logging-Konfiguration, Hauptklasse, Spiel-Argumente.
- Regeln und Merkmale wie beim offiziellen Launcher: Betriebssystem/Architektur, `has_custom_resolution`, Quick Play
  (Welt, Server, Realm; alte Versionen: Server per `--server`/`--port`). Demo-Modus nie.
- Classpath: erlaubte Bibliotheken in Dateireihenfolge, jede nur einmal, Client-JAR zuletzt. Bibliotheken alter
  Versionen mit `natives` kommen mit ihrem `artifact` auf den Classpath (wie beim offiziellen Launcher), ihr
  Native-Klassifikator wird entpackt. Trenner `;` unter Windows, sonst `:`.
- **Platzhalter in einem Durchgang** (auch `${path}` der Logging-Konfiguration): Werte werden nie erneut durchsucht.
  Ein Ordner namens `${auth_access_token}` bleibt Text, das Token steht nur hinter `--accessToken`. Die eigenen
  JVM-Argumente der Instanz werden danach unverändert eingefügt (nicht nach Platzhaltern durchsucht).
- `Debug` eines Startbefehls zeigt keine Argumente (nur ihre Anzahl).
- Programm und Argumente als Liste, **nie über eine Shell**. Unter Windows `javaw.exe` und kein Konsolenfenster.
- **Apple Silicon**: Versionen ohne ARM-Bibliotheken (bis 1.18) laufen wie beim offiziellen Launcher als Intel-Programm
  über Rosetta: Intel-Java und Intel-Bibliotheken. 1.19 und neuer laufen nativ.
- Gegen echte Versionsdateien gebaut (26.4.1, Snapshot, 1.21.4, 1.20.4, 1.19.2, 1.16.5, 1.13.2, 1.12.2, 1.8.9, 1.7.10,
  1.6.4, 1.5.2, 1.2.5, b1.7.3, a1.2.6, rd-132211; je Linux, Windows 64/32 Bit, macOS Intel/ARM): kein Platzhalter bleibt
  offen, die Rosetta-Erkennung stimmt (`cargo test -p dbl-launch --test online -- --ignored`). Das prüft den Befehl,
  nicht einen echten Start auf diesen Systemen.

## Log und Token

- Jede Zeile (stdout, stderr, Launcher-Zeilen, Absturzbericht) wird **vor allem anderen** maskiert: Token, Xbox-ID
  (XUID) und Installations-ID werden durch `***` ersetzt. Erst dann geht sie ins Fenster, in die Log-Datei, in die
  Analyse und zu mclo.gs.
- Sehr lange Zeilen werden erst maskiert und dann bei 16 KB geteilt; von einer Zeile ohne Ende wird immer so viel
  zurückgehalten, wie das längste Geheimnis lang ist. So wird kein Token zwischen zwei Stücken zerschnitten.
- Ins Fenster gehen die Zeilen gebündelt (etwa alle 150 ms), höchstens 5000 im Speicher; die Datei hat alles.
- Ein Schreibfehler der Log-Datei (Platte voll) beendet nur die Datei, nie das Spiel.
- Der Launcher wartet auf das Ende des **Prozesses**, nicht nur der Ausgabe: ein Hilfsprozess, der die Ausgabe offen
  hält, lässt die Instanz nicht ewig „laufen“. Danach höchstens 2 Sekunden für die letzten Zeilen.
- Wird der Launcher geschlossen, läuft das Spiel weiter (nur das Log endet). „Beenden“ beendet es.
- Filter (alles / Warnungen und Fehler / nur Fehler), Suche, folgt automatisch dem Ende.

## Crash-Analyse (`dbl_launch::crash`)

Nach einem Ende mit Fehlercode (nicht nach „Beenden“) werden die letzten 5000 Zeilen und ein neuer Absturzbericht aus
`crash-reports/` durchsucht. Codes mit Ursache und Lösung (DE/EN):

| Code | Erkannt an | Vorschlag |
|---|---|---|
| `OUT_OF_MEMORY` | `java.lang.OutOfMemoryError` | mehr RAM |
| `HEAP_TOO_LARGE` | `Could not reserve enough space …` | weniger RAM |
| `WRONG_JAVA` | `UnsupportedClassVersionError` (`class file version 65` → Java 21) | Java „Automatisch“ |
| `BAD_JVM_ARGUMENT` | `Unrecognized VM option` | Argument entfernen |
| `MISSING_MOD` | Fabric: `Mod 'X' … requires … Y, which is missing` | fehlenden Mod installieren |
| `LOADER_TOO_OLD` | Fabric: `… requires version N or later of mod 'Fabric Loader' …, but only the wrong version is present` | Knopf „Fabric Loader aktualisieren“ |
| `WRONG_MOD_VERSION` | dieselbe Meldung für einen anderen Mod oder Minecraft (höchstens 5) | passende Fassung wählen |
| `GRAPHICS_DRIVER` | GLFW 65542/65543, „does not support OpenGL“ | Grafiktreiber aktualisieren |
| `NATIVES` | `UnsatisfiedLinkError` | reparieren |
| `JVM_CRASH` | „A fatal error has been detected by the Java Runtime“ | Treiber, Java „Automatisch“ |
| `UNKNOWN_CRASH` | sonst | Log hochladen |

## mclo.gs

Nur auf Knopfdruck und nach einer Rückfrage („wird öffentlich gespeichert“). Hochgeladen wird genau die Log-Datei dieses
Laufs (Name aus `game-exited`; ohne eigenes Log – Start vorher gescheitert – gibt es keinen Knopf), bereits maskiert, gekürzt auf das Ende (höchstens 25 000 Zeilen / 10 MB). Nur HTTPS, keine Weiterleitungen, die
Antwort muss eine `https://mclo.gs/…`-Adresse sein; geöffnet werden nur solche Adressen.

## Tauri-Befehle und Ereignisse

- Befehle: `instances_list`, `instance_create`, `instance_delete`, `game_launch`, `game_stop`, `game_running`,
  `game_failed_start`, `game_log_upload`, `game_log_open`.
- Ereignisse: `game-status` (`preparing`, `java`, `running`, mit `offline`), `game-log` (Zeilen-Bündel),
  `game-exited` (Code, Dauer, beendet vom Nutzer, Befunde, Fehler), `game-start-failed`, `instances-changed`.
- Klappt ein Start nicht oder stürzt das Spiel ab, öffnet sich „Profile“ bei diesem Profil mit dem Grund, auch wenn
  das Spiel aus dem Tray oder über eine Verknüpfung kam. Bei einer Verknüpfung kann das passieren, bevor die Oberfläche
  geladen ist. Deshalb hebt Rust den Fehler auf, bis sie danach fragt (`game_failed_start`). Gibt es die Instanz einer
  Verknüpfung nicht mehr, steht das über der Liste.
- Spielzeit und „zuletzt gespielt“ werden nach jedem Spiel gespeichert; die Liste ist danach sortiert.
- Log-Dateien heißen `<zeit, 12 Stellen>-<nr>.log` (sortieren nach Zeit, zwei Starts in derselben Sekunde getrennt);
  hochgeladen werden höchstens die letzten 10 MB.
- Absturzbericht: nur ein neuer Bericht dieses Laufs (Berichte, die vor dem Start da waren, zählen nie).

## Startverhalten, Tray, Kommandozeile, Verknüpfung

- Einstellung „Beim Spielstart“ (settings.json, je Instanz überschreibbar): offen lassen, minimieren, in den Tray.
  Nach dem letzten Spiel kommt das Fenster zurück.
- Wird das Fenster geschlossen, während ein Spiel läuft, verschwindet es in den Tray (Log und Spielzeit laufen weiter)
  und der Launcher beendet sich nach dem letzten Spiel von selbst. Wird er vorher wieder geöffnet (auch über die
  Taskleiste), bleibt er offen. Nach einem Absturz oder während eines Downloads oder Imports kommt stattdessen das
  Fenster zurück.
  „Beenden“ im Tray schließt ihn sofort; das Spiel läuft als eigener Prozess weiter.
- Tray-Menü: „Launcher öffnen“, die letzten 5 Instanzen zum Schnellstart (nur solche, die starten können), „Beenden“ (Sprache aus den Einstellungen).
  Ohne Tray-Symbol (manche Linux-Desktops) wird statt „in den Tray“ minimiert, damit das Fenster nie unsichtbar bleibt.
- `darkbot-launcher --launch <id oder Name>`: startet die Instanz (Name nur, wenn er eindeutig ist). Läuft der Launcher
  schon, geht der Aufruf an ihn (ein Fenster, „single instance“).
- Desktop-Verknüpfung je Instanz (`instance_shortcut`): Windows `.lnk`, Linux `.desktop` (AppImage: der Pfad aus
  `$APPIMAGE`), macOS `.command` (`open -n`, damit die Argumente auch bei offenem Launcher ankommen). Der Dateiname
  enthält die ersten 8 Zeichen der Instanz-ID, so überschreiben sich gleich benannte Instanzen nicht. Auf manchen Linux-Desktops muss man sie einmal „Starten erlauben“.
- Downloads nutzen „Gleichzeitige Downloads“ und „Geschwindigkeitslimit“ aus den Einstellungen.
- settings.json: Änderungen nur über `settings_update` (nur geänderte Felder, alles geprüft, atomar geschrieben). Eine
  kaputte Datei wird als `settings.json.broken` aufgehoben, dann gelten die Standardwerte. Sprache, Theme, Akzentfarbe
  und Barrierefreiheit werden zusätzlich dort gespeichert.
- Einstellungsseite: `components/settings/sections.ts` ist die eine Liste, aus der Bereiche, Überschriften und Suche
  entstehen. Ein neuer Abschnitt kommt dort hinein und in `CONTENT` in `pages/Settings.tsx`. Ein Test prüft, dass die
  Suche jede Beschriftung findet, die auf der Seite steht.
- Akzentfarbe (`accentColor`, nur `#RRGGBB`, `null` = Theme): `theme/accent.ts` rechnet daraus alle Farben, die dazu
  gehören, und macht Schrift und Rahmen heller oder dunkler, bis der Kontrast reicht. Getestet mit jedem Theme und
  27 Farben von Schwarz bis Weiß.
- „Verzeichnis öffnen“ (`storage_open_folder`) öffnet nur den Datenordner. Einen anderen Pfad nimmt der Befehl nicht an.

## Launcher-Log und Speicher

- `logs/launcher.log`: Start des Launchers (Version, System), Spielstarts und -enden (Instanz-ID, Code, Befund-Codes),
  Update-Ereignisse und Fehlercodes. Höchstens 2 MB je Datei, die letzten 5 bleiben. Nie Tokens oder Kommandozeilen.
- Einstellungen → Speicher zählt die Ordner (Links werden nicht verfolgt). „Cache leeren“ leert nur `cache/` (wird bei
  Bedarf neu geladen; nicht während Download oder Spiel), „Papierkorb leeren“ löscht `backups/deleted/` endgültig.

## Teilen: Export und Import

- Export: Zip mit `instance.json` und dem Spielordner unter `.minecraft/` (ohne Natives). Vorher wird alles Persönliche
  oder Ausführbare entfernt: verknüpfter Ordner, eigener Java-Pfad, Konto, Umgebungsvariablen, **alle** JVM-Argumente,
  Pre-/Post-Launch, Quick Play, Herkunft. Nicht in den eigenen Instanz-/Spielordner speicherbar. Fehlt dem gewählten Namen
  das `.zip`, wird es angehängt; eine Datei, die schon so heißt, bleibt (dann „… (2).zip“).
- Aus dem Spielordner bleiben Logs, Absturzberichte (auch die von Java: dort steht das Zugangs-Token), die letzten
  Chat-Befehle, der Schlüssel zum Unterschreiben von Chat-Nachrichten und Dateien mit Anmeldungen draußen (`private()` in
  `dbl-instances`). Dazu gehören die Dateien anderer Launcher in einem verknüpften Ordner und die von Mods wie Essential
  oder In-Game Account Switcher. Wer so eine Datei bekommt, kann das Konto benutzen. Erkannt wird am Namen; ein
  unbekannter Mod kann trotzdem etwas unter `config/` ablegen.
- Duplizieren kopiert alles, auch diese Dateien: Die Kopie bleibt ja auf demselben Computer. Ist der Spielordner selbst
  verknüpft, benutzen ihn danach beide; das sagt die Meldung.
- Verknüpfte Ordner in der Instanz kommen beim Duplizieren und beim Export nicht mit, die Meldung nennt sie.
- Solange eine Instanz dupliziert oder exportiert wird, startet sie nicht: Das Spiel würde die Dateien dabei ändern. Das
  gilt je Instanz. Benutzen mehrere Instanzen (oder ein anderer Launcher) denselben verknüpften Ordner, vor dem Export alle
  Spiele darin beenden, sonst kann der Welt in der Zip das Neueste fehlen.
- Import: dieselbe Bereinigung noch einmal (eine fremde Datei kann alles enthalten). JVM-Argumente werden komplett
  verworfen, weil Argumentdateien (`@datei`) oder `-XX:VMOptionsFile` jede Sperrliste umgehen. Grenzen: 200 000 Dateien,
  8 GB, je Datei höchstens 200-fach gepackt; Pfade nach außen und Verknüpfungen werden abgelehnt bzw. übersprungen;
  ein fehlgeschlagener Import hinterlässt nichts.
- Knopf „Aus anderem Launcher“: siehe [IMPORT.md](IMPORT.md).
- Eigene JVM-Argumente, die fremden Code laden können, zeigt die Oberfläche mit einer Warnung (sie bleiben erlaubt,
  wenn man sie selbst eintippt).
- Ein verknüpfter `.minecraft`-Ordner darf nicht das Laufwerk, der Datenordner des Launchers oder dessen Elternordner sein.

## Offen

- Pre-/Post-Launch-Befehle laufen noch nicht (werden auch nicht angenommen oder importiert).
- Modloader OptiFine, LiteLoader, Legacy Fabric (die anderen gehen, `docs/LOADER.md`).
- Vor dem Start werden die Asset-Dateien nicht einzeln geprüft (nur Classpath, Natives, Asset-Index); dafür ist
  „Installieren / Reparieren“ da.

## Nicht auf der VM geprüft

Ein echter Spielstart: Er braucht ein angemeldetes Konto (Mojang hat am 31.12.2026 freigegeben) und einen Bildschirm.
Geprüft ist alles bis dahin: Startbefehl gegen echte Versionsdateien, Start eines Schein-„Java“ mit Absturz, Stoppen,
Maskierung, Log-Datei, Analyse. Windows und macOS sind nicht ausgeführt, nur die Befehle dafür geprüft.
