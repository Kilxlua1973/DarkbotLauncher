# Downloads – so funktionieren sie

## Ablauf „Version installieren“

1. **Versionsliste** von `piston-meta.mojang.com`, zwischengespeichert in `cache/` (dadurch auch offline sichtbar).
2. **Versionsdatei** (`versions/<id>/<id>.json`), geprüft gegen den SHA1 aus der Liste.
3. **Asset-Index** (`assets/indexes/<id>.json`), geprüft gegen den SHA1 aus der Versionsdatei.
4. **Alle Dateien** in einem Lauf:
   - Client-JAR → `versions/<id>/<id>.jar`
   - Bibliotheken → `libraries/` (einmal für alle Instanzen), nur die für dieses System
   - Assets → `assets/objects/<ab>/<hash>` (einmal für alle Versionen)
   - Logging-Konfiguration → `assets/log_configs/`

Alte Versionen (bis 1.7, Asset-Index `legacy`/`pre-1.6`) erwarten die Assets unter ihrem Namen. Sie werden zusätzlich als Hardlink unter `assets/virtual/<index>/` abgelegt, ohne zusätzlichen Speicher; geht das nicht, als Kopie.
Bei `map_to_resources` verlinkt das Start-Modul diesen Ordner später als `resources/` im Spielordner.
Wichtig fürs Start-Modul: Hardlinks teilen sich die Datei mit `assets/objects`. Ändert das Spiel dort etwas, ändert sich auch das Objekt. Eine Reparatur erkennt das per SHA1 und ersetzt die Datei. Trotzdem sollte `resources/` als Kopie oder schreibgeschützt eingebunden werden.
Native Bibliotheken alter Versionen meldet die Installation zurück. Das Start-Modul entpackt sie vor dem Spielstart.

Derselbe Aufruf **repariert** auch: Korrekte Dateien werden übersprungen, kaputte oder fehlende neu geladen.

## Download-Motor

- Mehrere Dateien gleichzeitig (Standard 8), eine Verbindung pro Server wird wiederverwendet.
- Jede Datei wird beim Laden per **SHA1 und Größe** geprüft. Erst danach wird `name.part` zu `name`. Kaputtes landet nie am Ziel.
- **Fortsetzen:** Nach einem Abbruch (auch Absturz) wird die `.part`-Datei per HTTP-Range weitergeladen.
- **Wiederholen:** Bei Netzfehlern, 5xx oder kaputter Prüfsumme bis zu 3-mal, mit wachsender Pause. Bei 404 nicht.
- **Geschwindigkeitslimit** (optional) gilt für alle Downloads zusammen.
- **Abbrechen** wirkt sofort, auch während des Verbindungsaufbaus oder einer langsamen Antwort.
- Eine vollständige `.part`-Datei, z. B. nach einem Absturz kurz vor dem Umbenennen, wird nach der Prüfung direkt übernommen.
- Weiterleitungen werden nur zu offiziellen Servern befolgt (Mojang, für Modloader die Server von Fabric, Quilt, Forge und NeoForge).

## Sicherheit

- Spieldateien nur von **offiziellen Mojang-Servern** über HTTPS (`*.mojang.com`, `*.minecraft.net`). Fremde Adressen in Versionsdaten werden abgelehnt.
- Modloader-Dateien nur von genau `meta.fabricmc.net`, `maven.fabricmc.net`, `meta.quiltmc.org`, `maven.quiltmc.org`, `files.minecraftforge.net`, `maven.minecraftforge.net`, `maven.neoforged.net` (HTTPS), immer mit Prüfsumme (siehe `docs/LOADER.md`).
- Pfade aus den Versionsdaten werden geprüft: kein `../`, kein absoluter Pfad, kein Laufwerk.

## Spiegel

Laut Auftrag sollen Spieldateien nur von offiziellen Servern kommen. Fremde Spiegel (z. B. BMCLAPI) nutze ich deshalb für Mojang-Dateien nicht.
Der Motor kann trotzdem mehrere Adressen je Datei. Das ist gedacht für später, z. B. bei Mods mit Ersatz-CDN.

## Praxistest (26.12.2026, gegen Mojang)

- `rd-132211`: 478 Dateien, 48 MB in 1,4 s. Zweiter Lauf: alles übersprungen (0,3 s).
- `1.12.2`: hart abgebrochen (`kill -9`) nach 0,8 s. Neustart: 93 fertige Dateien übersprungen, Rest geladen (141 MB), keine `.part`-Reste.

Selbst ausprobieren: `CARGO_BUILD_JOBS=2 cargo run -p dbl-download --example install -- 1.12.2 /tmp/dbl-test`
