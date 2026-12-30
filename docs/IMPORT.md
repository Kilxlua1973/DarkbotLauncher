# Import aus anderen Launchern

Unter „Instanzen“ → „Aus anderem Launcher“. Der Launcher sucht in den üblichen Ordnern, zeigt, was er findet, und kopiert
das Ausgewählte. Der andere Launcher wird **nie verändert**: Alles dort wird nur gelesen.

Bausteine: `crates/dbl-import` (finden und lesen), `crates/dbl-instances` (kopieren),
`apps/launcher/src-tauri/src/import.rs` (Ablauf), `apps/launcher/src/components/ImportLaunchers.tsx` (Oberfläche).

## Welche Launcher

| Launcher | Woran erkannt | Spielordner |
|---|---|---|
| Minecraft Launcher | `.minecraft/launcher_profiles.json` (Microsoft Store: `…_microsoft_store.json`) | `.minecraft` oder `gameDir` des Profils |
| Prism, PolyMC, MultiMC | `instance.cfg` + `mmc-pack.json` | `minecraft` oder `.minecraft` in der Instanz |
| CurseForge | `minecraftinstance.json` | Instanzordner |
| Modrinth App | Datenbank `app.db` | `profiles/<ordner>` |
| ATLauncher | `instance.json` mit Teil `launcher` | Instanzordner |
| GDLauncher | `instance.json` mit `game_configuration`; alt: `config.json` mit `loader` | `instance/`; alt: Instanzordner |
| FTB App | `instance.json` mit `mcVersion` | Instanzordner |

Die üblichen Ordner stehen in `places.rs` (Windows, macOS, Linux, dort auch Flatpak und Snap). Verschobene Ordner findet
der Launcher über die Einstellungen des anderen Launchers. Alles andere geht über „Ordner auswählen …“: eine einzelne
Instanz, ein Ordner voller Instanzen oder der ganze Ordner eines (portablen) Launchers.

## Was mitkommt

- Alles im Spielordner: Welten, Mods, Ressourcenpakete, Einstellungen, Screenshots.
- Name, Gruppe, Minecraft-Version, Modloader, Spielzeit, zuletzt gespielt, eigene Fenstergröße und eigener
  Arbeitsspeicher. Ohne eigenen Arbeitsspeicher gilt die Empfehlung für diesen Computer und die Zahl der Mods.
  Bei GDLauncher kommt die Gruppe nicht mit (sie steht nur in seiner Datenbank), bei der FTB App die Fenstergröße nicht.

## Was nicht mitkommt

- Java-Pfad, JVM-Argumente, Umgebungsvariablen, Befehle vor und nach dem Spiel, Konto: Sie gehören zum anderen Launcher
  oder könnten etwas ausführen.
- Dateien des anderen Launchers selbst, beim Minecraft Launcher auch `assets`, `libraries`, `versions` und seine
  Konto-Dateien. Spieldateien lädt der Launcher neu und geprüft.
- Verknüpfte Ordner im Spielordner: Ihnen wird nicht gefolgt, das Ergebnis nennt sie.
- Jar-Mods und selbst geänderte Bestandteile (Prism, MultiMC). Die Liste weist darauf hin.
- Symbole und die Herkunft eines Modpacks (kommt mit den Modpacks).

Ein Modloader, den der Launcher nicht kennt, wird zu Vanilla mit Hinweis: Die Welten zählen mehr. Lässt sich eine
Instanz gar nicht lesen, steht sie mit dem Grund in der Liste, statt zu verschwinden.

Fabric und Quilt starten schon (`docs/LOADER.md`). Instanzen mit Forge, NeoForge und anderen kommen mit, starten aber erst
nach einem späteren Update. Sie stehen auf der Startseite deshalb hinten und nicht im Tray-Menü.

## Ablauf beim Kopieren

1. Zählen: Größe aller ausgewählten Instanzen, dann Vergleich mit dem freien Platz. 500 MB bleiben immer frei, eine volle
   Platte stört auch andere Programme. Reicht es nicht, wird nichts kopiert.
2. Kopieren, eine nach der anderen. Klappt eine nicht (Datei geöffnet, kein Zugriff), geht es mit der nächsten weiter.
3. `instance.json` kommt zuletzt. So steht nie eine halbe Instanz in der Liste.

Abbrechen geht jederzeit; fertige Instanzen bleiben, die angefangene wird entfernt. Wird der Launcher mittendrin beendet,
räumt er beim nächsten Start auf. Er erkennt seine angefangenen Kopien an der Datei `.unfinished`; einen Ordner ohne diese
Datei löscht er nie, auch wenn die `instance.json` fehlt. Solange eine Kopie läuft, ist die Datei gesperrt: So räumt auch
ein zweiter Launcher sie nicht weg.

## Modrinth App

Ihre Instanzliste ist eine SQLite-Datenbank, in der auch ihre Anmeldung liegt. Der Launcher öffnet sie nur lesend, fragt
nur Instanzen und Ordner ab, legt keine Kopie an und ändert dort keine Datei. Die neuesten Änderungen stehen oft in einer
zweiten Datei (`app.db-wal`), solange die App läuft oder wenn sie nicht sauber beendet wurde; auch die liest er mit
(`readonly_shm`). Fehlt die dazugehörige `app.db-shm`, kommt der Hinweis, die App einmal zu öffnen. Denselben Hinweis gibt
es bei Daten einer sehr alten App ohne Datenbank: Die heutige übernimmt sie beim ersten Start.

## Nicht auf der VM geprüft

Die Tests bauen die Ordner aller neun Launcher so nach, wie deren Quelltext sie beschreibt. CurseForge ist nicht offen: Dort
gelten echte `minecraftinstance.json` aus öffentlichen Modpack-Projekten als Vorlage. Mit echten Installationen ist der
Import noch nicht gelaufen, unter Windows und macOS auch nicht.
