# Java – so kommt das passende Java ins Spiel

Spieler müssen kein Java installieren. Beim „Installieren / Reparieren“ einer Version lädt der
Launcher nach den Spieldateien das Java, das diese Version verlangt (`javaVersion` in der
Versionsdatei; fehlt die Angabe, wie bei uralten Versionen, ist es Java 8).

## Reihenfolge (`JavaManager::ensure`)

„Installieren / Reparieren“ in der App nutzt immer den **Prüfmodus**:

1. **Mojang** (offiziell, genau passend), wenn Mojang für dieses System die Komponente hat:
   - Liste `all.json` von `piston-meta.mojang.com` (ohne Internet: die zuletzt gespeicherte Kopie).
   - Je System und Komponente ein Manifest mit jeder Datei (SHA1, Größe), Ordnern und Verknüpfungen.
   - Vorhandene Dateien werden per SHA1 geprüft, nur fehlende oder kaputte werden geladen. Ist alles da, wird nichts geladen.
   - Geladen wird nur von Mojang-Servern.
   - War früher Adoptium als Ausweg installiert, wird jetzt Mojang genommen.
2. **Adoptium** (Eclipse Temurin), wo Mojang nichts hat, z. B. Linux auf ARM:
   - Ein schon installiertes Adoptium-Java wird einmal gestartet; läuft es, bleibt es.
   - Sonst erst JRE, dann JDK. Für Java 8 auf Apple Silicon die Intel-Version (Rosetta). Für Windows auf ARM zusätzlich die x64-Version (Windows emuliert sie).
   - Prüfung per **SHA256** aus der Adoptium-API. Weiterleitungen nur zu `adoptium.net`, `github.com`, `githubusercontent.com` und deren Unterdomains, nur HTTPS. Dateiname nur einfach und `.zip`/`.tar.gz`.
   - Erst in einen `.tmp`-Ordner entpackt, dann umbenannt. Das Archiv wird danach gelöscht.
3. **Keine Mojang-Liste** (offline und keine gespeicherte Kopie): ein installiertes Mojang-Java wird genommen, sonst Adoptium versucht.
   Scheitert das auch wegen Netz, wird der Mojang-Fehler gemeldet. Scheitern bei Mojang einzelne Dateien, gibt es keinen Ausweg; der Fehler wird gemeldet.
4. **Java 16** (Minecraft 1.17) gibt es nicht überall (Apple Silicon, Windows ARM bei Mojang). Ist es nicht zu bekommen
   (auch wenn dafür nur das Netz fehlt), wird Java 17 genommen; das startet 1.17 auch.
   Auf Windows ARM wird für 16 zuerst das emulierte x64-Java 16 von Adoptium genommen (läuft, aber langsamer als ein natives 17).
   Übernimmt Mojang eine Version, wird ein früherer Adoptium-Ausweg derselben Version gelöscht.
5. Zum Schluss wird das Java **einmal gestartet** (`-XshowSettings:properties -version`, ohne Shell, 15 s Zeitlimit,
   höchstens 1 MB Ausgabe, unter Windows ohne Konsolenfenster). Das Java muss wirklich im eigenen Ordner liegen (Links aufgelöst)
   und die Hauptversion muss stimmen. Erst dann wird die Merkdatei `.dbl-runtime.json` geschrieben.

Ohne Prüfmodus (für den späteren Spielstart gedacht) wird ein Ordner mit Merkdatei sofort genommen, ohne Internet.

Nicht zu bekommen: Java auf Linux 32 Bit außer Java 8 (Mojang `linux-i386`), und Systeme, für die weder Mojang noch Adoptium etwas bauen.
Dann kommt `java_unavailable`.

| Komponente (Mojang) | Java |
|---|---|
| `jre-legacy` | 8 |
| `java-runtime-alpha` | 16 |
| `java-runtime-beta`, `java-runtime-gamma` | 17 |
| `java-runtime-delta` | 21 |
| `java-runtime-epsilon` | 25 |

## Ordner

```
java/mojang/<plattform>/<komponente>/      z. B. java/mojang/linux/java-runtime-epsilon/
java/adoptium/<major>-<os>-<arch>/         z. B. java/adoptium/21-linux-aarch64/
cache/java/                                all.json, Manifeste (offline nutzbar), Archive nur während der Installation
```

## Sicherheit

- Pfade aus Manifesten und Archiven werden geprüft: keine absoluten Pfade, kein `..`, keine Laufwerksbuchstaben.
- Verknüpfungen müssen im Java-Ordner bleiben (bei tar-Hardlinks ab dem Archiv-Anfang gezählt).
- Link-Ziele: `..` nur am Anfang (wie `../java.base/X`), danach nur Namen.
- Keine Ketten: Unter einer Verknüpfung darf nichts liegen, und eine Verknüpfung darf weder auf eine andere zeigen noch durch eine hindurch
  (Groß-/Kleinschreibung zählt dabei nicht, wegen macOS und Windows). Bei Mojang muss sie auf eine Datei oder einen Ordner
  aus dem Manifest zeigen. Alle 37 echten Mojang-Manifeste erfüllen das (geprüft am 29.12.2026).
- Vor dem Laden werden alte Verknüpfungen entfernt, wo das Manifest Ordner oder Dateien erwartet. Beim Anlegen wird auf der
  Platte nochmals geprüft, dass kein Ordner auf dem Weg eine Verknüpfung ist. Nach dem Entpacken eines Archivs wird jede
  Verknüpfung aufgelöst und muss im Ordner bleiben; das gilt auch nach der Mojang-Installation. Zeigt eine Verknüpfung ins
  Leere, wird ihr Text geprüft. Alte Verknüpfungen, die das neue Manifest nicht mehr hat, werden entfernt.
- Aus Archiven werden nur die normalen Rechte übernommen (kein setuid/setgid).
- Ein vom Nutzer eingegebener Pfad wird nur gestartet, wenn die Datei `java`, `java.exe` oder `javaw.exe` heißt.
- Unter Windows startet das Spiel später mit `javaw.exe` (kein Konsolenfenster), `java.exe` dient zum Prüfen.

## Oberfläche

- „Installieren / Reparieren“ zeigt erst den Fortschritt der Spieldateien, dann „Java wird geladen …“.
  Am Ende steht „Java 21 ist bereit (Mojang)“. Rust meldet das Ende des Laufs zusätzlich mit dem Ereignis `download-finished`;
  danach wird auch die Java-Liste in den Einstellungen neu geladen.
- Einstellungen → Java: vom Launcher installierte Versionen, auf dem Computer gefundene (JAVA_HOME, PATH, übliche Ordner)
  und „Java-Pfad prüfen“. Ein eigener Pfad je Instanz kommt mit dem Instanz-Modul.
- Tauri-Befehle: `java_list`, `java_probe`. Fehlercodes `java_unavailable`, `java_download_failed`, `java_unsafe`,
  `java_not_found`, `java_broken`, `java_io` (plus `network`, `cancelled`), Texte DE/EN.

## Tests

- `cargo test -p dbl-java`: Einheitstests plus Installation gegen einen Schein-Server (Mojang mit Ausführrecht und
  Verknüpfungen, zweiter Lauf ohne Anfrage, Adoptium tar.gz und zip, falsche Prüfsumme, fehlender Build, böse Archive).
- Echt, auf Wunsch (braucht etwa 270 MB Platz, wird nicht von selbst gelöscht):
  `DBL_JAVA_TEST_HOME=/leerer/ordner cargo test -p dbl-java --test online -- --ignored --test-threads=1`
  Zuletzt am 29.12.2026 auf Linux x64 gelaufen: Java 25 von Mojang und Java 21 von Adoptium, beide gestartet, und alle
  37 Mojang-Manifeste durch die Prüfungen.
- `JavaManager::for_tests` gibt es nur mit dem Feature `test-util` (nur die Tests schalten es ein).
- Nicht auf der VM geprüft: Windows (auch das Konsolenfenster-Flag, dort nicht kompiliert), macOS (auch Rosetta), Linux ARM.

## Offen für spätere Module

- Instanz-Modul: Ein eigener Java-Pfad je Instanz darf nicht in `java/adoptium/…` zeigen; dieser Ordner wird gelöscht,
  sobald Mojang dieselbe Version übernimmt. Bei abweichender Hauptversion warnen.
- Fällt Java 16 aus einem anderen Grund als „nicht verfügbar“ aus (z. B. Netz, Prüfsumme), wird still Java 17 genommen.
  Sobald es ein Launcher-Log gibt, dort vermerken.
