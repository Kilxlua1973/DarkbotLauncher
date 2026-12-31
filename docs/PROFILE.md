# Profile, Mods und Skins

Stand: 31.12.2026. Ein Profil ist das, was im Code „Instanz“ heißt: ein eigener Ordner mit eigener Minecraft-Version,
eigenem Mod-Loader, eigenen Mods, Welten und Einstellungen. Zwei Profile teilen sich nichts, was man verändern kann. Nur
die unveränderlichen Dateien von Mojang liegen einmal für alle da.

## Was es kann

| Wo | Was |
|---|---|
| Seite „Profile“ | Liste mit Suche, Sortierung, Filter, Favoriten, eigenen Gruppen; anlegen, importieren, DarkCraft mit einem Klick |
| Ein Profil | Mods, Ressourcenpakete, Shader, Datenpakete, Welten, Bilder, Protokoll, Dateien; Einstellungen, kopieren, exportieren, löschen |
| Seite „Mods“ | Suche bei Modrinth mit Filtern; Modpacks werden ein eigenes Profil |
| Seite „Skins“ | Sammlung auf diesem Computer, Vorschau in 3D, anziehen; die Umhänge, die dem Konto gehören |
| Kopfzeile | laufende Spiele mit „Beenden“, alle Bilder, die letzten Meldungen, Konto |

## Feste Regeln

- **Geladen wird nur von Modrinth** (und den Quellen, die das Format `.mrpack` erlaubt: GitHub und GitLab), nur über HTTPS
  und immer mit SHA-512-Prüfsumme. Passt sie nicht, kommt die Datei nicht ins Profil. Liste der Server:
  `dbl_content::pack::HOSTS`.
- **Nichts landet außerhalb des Profils.** Namen aus dem Internet, aus Zips und aus `.mrpack` werden nur über
  `dbl_content::names` zu Pfaden; `..`, Laufwerke, Verknüpfungen und Gerätenamen von Windows lehnt der Launcher ab.
- **Löschen heißt Papierkorb.** Profile, Welten, Mods und Bilder liegen danach unter `backups/`, bis man den Papierkorb in
  den Einstellungen leert. „Rückgängig“ steht in der Meldung und unter der Glocke.
- **Vor einem Wechsel der Minecraft-Version** kommt das ganze Profil als Zip nach `backups/profiles/`. Klappt das nicht,
  bleibt die Version, wie sie ist. Beim ersten Start einer neuen Fassung des Launchers sichert er außerdem die
  Einstellungen aller Profile.
- **Während ein Spiel läuft**, lassen sich seine Mods nicht ändern. Name, Bild, Gruppe, Pakete und Shader schon.
- **Keine Attrappen.** Was es nicht gibt (Freunde online, Umhänge für alle), steht auch nicht da.

## Was nach außen geht

- Suche und Fassungen: an `api.modrinth.com`, Bilder an `cdn.modrinth.com`.
- Um eigene Dateien zu erkennen, gehen beim Öffnen eines Reiters deren SHA-512-Prüfsummen an Modrinth, keine Namen und
  keine Dateien. Eine Antwort merkt sich der Launcher in `cache/`.
- Skins und Umhänge: an `api.minecraftservices.com`, mit dem Konto, das sie trägt. Den Schlüssel dafür holt der
  Rust-Teil aus der Anmeldung; die Oberfläche bekommt ihn nie.

## Ein Klick: DarkCraft

„Auf den Server“ sucht das Profil mit der Adresse `mc.dark-bot.eu` (Feld `server` im Profil). Gibt es keins, legt der
Launcher es an: Name, Bild, die Version des Servers und Fabric. Dann lädt er, was fehlt, und startet Minecraft direkt auf
den Server. Version und Adresse stehen in `apps/launcher/src/lib/profiles.ts` (`DARKCRAFT`).

## Technik

- `crates/dbl-content`: was in einem Profil steckt, Modrinth, `.mrpack`, Welten, Bilder, „aus einem anderen Profil holen“.
- `crates/dbl-instances`: Ordner, Kopie, Export und Import, Papierkorb, Sicherung.
- `apps/launcher/src-tauri/src/content.rs`, `profile.rs`, `skins.rs`, `pictures.rs`: die Befehle für die Oberfläche.
  Bilder von der Platte kommen über die eigene Adresse `dbl-bild:`; sie gibt nur her, was zu einem Profil gehört.
- Die Spielfigur ist aus CSS gebaut, ohne WebGL: Die Startseite braucht dadurch auch auf schwachen Computern kaum Leistung.
