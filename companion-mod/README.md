# Das Menü im Spiel

Eine kleine Fabric-Mod, die im Launcher steckt. Startest du ein passendes Profil, gibt der Launcher sie dem Spiel mit.
Sie liegt nie im Mod-Ordner des Profils und lässt sich in den Einstellungen des Profils ausschalten.

| Minecraft | Ordner | Datei |
|---|---|---|
| 26.4, 26.4.1 | `mc26.4/` | `darkbot-26.4.jar` |
| 1.21.10 (DarkCraft) | `mc1.21.10/` | `darkbot-1.21.10.jar` |

Nur mit Fabric und Quilt. Vanilla, Forge und NeoForge starten wie immer, ohne das Menü.

## Was sie kann

- **Menü und Bearbeiten:** rechte Umschalttaste. Jede Anzeige lässt sich verschieben und in der Größe ändern. Alles ist
  einzeln an- und ausschaltbar; Vorlagen speichern eine ganze Einstellung.
- **Konto wechseln** ohne Neustart, auf dem Titelbild, in der Serverliste und im Pausemenü. Die Anmeldung bleibt im
  Launcher: Die Mod bekommt über eine Leitung auf diesem Computer (`DARKBOT_LINK`) nur, was das Spiel zum Spielen
  braucht, und schreibt es nirgends hin.
- **Anzeigen** (FPS, Ping, Tasten, Rüstung …), **Spielteile** verschieben (Chat, Bossleiste …), **Bild** (Zoom, Helligkeit,
  Fadenkreuz …), **Komfort** (Wegpunkte, Shulker-Vorschau, Sprinten …). Die ganze Liste steht im Menü.
- **Eigene Capes:** Nur du selbst siehst sie.

Manche Server verbieten einzelne Hilfen wie Umsehen, Lebensanzeige oder Trefferboxen. Sie sind am Anfang aus.

## Aufbau

- `common/`: alles, was Minecraft nicht kennt (Einstellungen, Menü, Anzeigen, Spiele, Leitung zum Launcher). Einfaches
  Java 21, braucht nur Gson.
- `mc…/`: je Minecraft-Version die Verbindung ins Spiel. `mc/` zeichnet und rechnet, `mixin/` sind die Griffe ins Spiel.
  Geht ein Teil schief, schaltet `Core.guard` nur ihn ab und das Spiel läuft weiter.
- Zum Laufen genügt der Fabric Loader; Fabric API brauchen nur die Tests.
- Die Texte (deutsch und englisch) liegen in `common/src/main/resources/darkbot/lang/`.

## Bauen und testen

Java 21 und 25, dazu Gradle 9.9.4 (kein Wrapper im Repo):

```bash
gradle -p companion-mod build
```

Das baut beide Dateien und lässt die Tests von `common/` laufen. Danach kopierst du sie nach
`apps/launcher/src-tauri/companion/`; `build.rs` baut sie in den Launcher ein. Fehlen sie, läuft der Launcher ohne das
Menü. Nur ein Release bricht dann ab (`DARKBOT_COMPANION`). In GitHub macht das alles `.github/actions/companion`.

Im echten Spiel, mit einem Bild von jeder Funktion (braucht einen Bildschirm oder Xvfb, kein Konto):

```bash
DARKBOT_LINK=47123:nur-ein-test-ohne-konto gradle -p companion-mod :mc1.21.10:spieltest
```

## Eine neue Minecraft-Version

1. Ordner der nächsten Version kopieren, in `settings.gradle` eintragen, Versionen in `build.gradle` und
   `fabric.mod.json` ändern.
2. Übersetzen, Griffe anpassen, `spieltest` laufen lassen und die Bilder ansehen.
3. In `apps/launcher/src-tauri/src/companion.rs` (`FITS`) und in `release.yml` (`DARKBOT_COMPANION`) eintragen.
