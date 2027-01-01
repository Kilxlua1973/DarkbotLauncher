# Profile, Mods, Skins und Capes

Stand: 01.01.2027. Ein Profil ist das, was im Code „Instanz“ heißt: ein eigener Ordner mit eigener Minecraft-Version,
eigenem Mod-Loader, eigenen Mods, Welten und Einstellungen. Zwei Profile teilen sich nichts, was man verändern kann. Nur
die unveränderlichen Dateien von Mojang liegen einmal für alle da.

## Was es kann

| Wo | Was |
|---|---|
| Seite „Profile“ | Liste mit Suche, Sortierung, Filter, Favoriten, eigenen Gruppen; anlegen, importieren, DarkCraft mit einem Klick |
| Ein Profil | Mods, Ressourcenpakete, Shader, Datenpakete, Welten, Bilder, Protokoll, Dateien; Einstellungen, kopieren, exportieren, löschen |
| Seite „Mods“ | Suche bei Modrinth mit Filtern; beim Installieren fragt ein Fenster, in welches Profil; Modpacks werden ein eigenes |
| Seite „Skins“ | Sammlung auf diesem Computer, Vorschau in 3D, anziehen |
| Seite „Capes“ | eigene Capes aus einem Bild oder einer Vorlage, Favoriten, die Capes des Minecraft-Kontos, anlegen und ablegen |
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
- **Keine Attrappen.** Was es nicht gibt (Freunde online, eigene Capes für alle sichtbar), steht auch nicht da.

## Was nach außen geht

- Suche und Fassungen: an `api.modrinth.com`, Bilder an `cdn.modrinth.com`.
- Um eigene Dateien zu erkennen, gehen beim Öffnen eines Reiters und beim Installieren deren SHA-512-Prüfsummen an
  Modrinth, keine Namen und keine Dateien. Eine Antwort merkt sich der Launcher in `cache/`.
- Skins und die Capes des Kontos: an `api.minecraftservices.com`, mit dem Konto, das sie trägt. Den Schlüssel dafür
  holt der Rust-Teil aus der Anmeldung; die Oberfläche bekommt ihn nie.
- Eigene Capes gehen nirgendwo hin. Sie liegen in `capes/` im Ordner des Launchers.

## Eigene Capes

Minecraft kennt nur Capes, die Mojang verteilt. Ein eigenes malt deshalb das DarkBot-Menü im Spiel (siehe
[`companion-mod/`](../companion-mod/README.md)), und nur für den Spieler selbst. Andere sehen weiter das Cape vom
Minecraft-Konto. Ein Cape ist ein PNG mit 64 × 32 Punkten oder einem Vielfachen davon; aus jedem anderen Bild macht der
Launcher eines (`apps/launcher/src/lib/capeArt.ts`). Eines gilt für den ganzen Launcher, und ein laufendes Spiel erfährt
jeden Wechsel sofort.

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
