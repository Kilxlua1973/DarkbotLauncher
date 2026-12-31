# DarkBot-Konto

Der Launcher ist ein weiteres Gerät des vorhandenen DarkBot-Kontos. Er spricht mit derselben API wie die
DarkBot-App; ein eigenes Backend oder eine eigene Datenbank gibt es nicht. Zum Spielen braucht man das Konto nicht.

## Anmelden

| Weg | So geht es |
|---|---|
| **Im Browser bestätigen** | Der Launcher zeigt eine zweistellige Zahl und öffnet dark-bot.eu im eigenen Browser. Dort, mit dem DarkBot-Konto angemeldet, die Zahl eintippen. Gilt nur kurz; wie lange, legt DarkBot fest, und der Launcher zählt mit. |
| **Code vom Bot** | DarkBot privat `\login` schreiben (WhatsApp, Discord oder Telegram) und den Code `DARK-XXXX-XXXX` im Launcher eintippen. Gilt nur kurz und nur einmal. |

- **Voraussetzung für den Weg im Browser:** Es muss die Seite geben, auf die der Link von DarkBot zeigt
  (`https://dark-bot.eu/app/qr.html`). Der Launcher sieht erst nach, höchstens 5 Sekunden lang. Fehlt sie (404 oder 410),
  bleibt der Browser zu, und der Launcher schickt zum Code vom Bot. Sobald es sie gibt, geht der Weg von allein.
- Anmelden mit E-Mail und Passwort gibt es im Launcher bewusst nicht.
- Beim Code fragt der Launcher **vorher** nach der Zustimmung (Datenschutz, Nutzungsbedingungen, Mindestalter
  12 Jahre, unter 16 mit Einverständnis der Eltern). DarkBot verlangt sie, wenn mit dem Code ein neues Konto entsteht,
  und der Code wäre dann schon verbraucht. Ohne Zustimmung sendet der Launcher deshalb nichts.
- Danach kommt, je nach Konto, ein zweiter Schritt: Code aus der Authenticator-App, Passwort des DarkBot-Kontos oder,
  bei einem neuen Gerät, ein Code per E-Mail bzw. die Freigabe auf einem bekannten Gerät. Verlangt DarkBot etwas, das
  der Launcher nicht kennt, sagt er das, statt ein leeres Formular zu zeigen.
- Zuletzt zeigt der Launcher das Konto: „Bist du das?“ **Erst nach dem Ja wird es gespeichert.** Bei Nein, Abbrechen
  oder Schließen des Launchers beendet er die Sitzung bei DarkBot gleich wieder. Bestätigt DarkBot das bei Nein oder
  Abbrechen nicht (z. B. ohne Netz), sagt der Launcher, dass dieses Gerät dort noch in der Liste stehen kann.

## Was wo gespeichert wird

| Was | Wo |
|---|---|
| Erneuerungstoken | Nur im Schlüsselbund des Systems (`de.darkbot.launcher`, `<id>:darkbot-refresh`). Gibt es keinen, nur im Arbeitsspeicher: Dann gilt die Anmeldung bis zum Schließen und endet dabei auch bei DarkBot. |
| Zugriffstoken (15 Minuten gültig) | Nur im Arbeitsspeicher |
| Name, Benutzername, DarkBot-ID, Zeitpunkt der Anmeldung | `darkbot.json` im Datenordner |
| Gerätekennung (zufällige UUID) | `darkbot.json`. Bleibt beim Abmelden, damit DarkBot den Rechner wiedererkennt. Allein öffnet sie nichts. |
| Warum DarkBot die Anmeldung beendet hat | `darkbot.json`, bis zur nächsten Anmeldung |
| Rolle, Bots, Status, Meldungen, Geräte | Nirgends, immer frisch vom Server |

Tokens stehen in keiner Datei, keinem Protokoll und keinem Fehlertext und gehen nie an die Oberfläche. Eingetippte Codes
und Passwörter werden nur weitergereicht, nie gespeichert.

## Was an dark-bot.eu geht

| Wann | Was |
|---|---|
| Beim Anmelden | Gerätename „DarkBot Launcher (Windows)“ (oder macOS, Linux), Version des Launchers, Gerätekennung, eingetippter Code oder Passwort, Zustimmung |
| Vor dem Öffnen des Browsers | Ein Aufruf der Seite zum Bestätigen, ohne den Schlüssel hinter dem `#` im Link |
| Angemeldet, beim Start | Eine Abfrage des eigenen Kontos (Name, Rolle) |
| Angemeldet, solange die Seite „DarkBot“ offen und das Fenster zu sehen ist | Alle 30 Sekunden Konto, Status und Bots, alle 60 Sekunden die Meldungen, beim Öffnen und Zurückkommen die Geräte |
| Auf Klick | „Gelesen“ markieren, ein Gerät abmelden |
| Beim Schließen, nur ohne Schlüsselbund oder mitten in der Anmeldung | Die Abmeldung |
| Etwa alle 15 Minuten, nur bei Benutzung | Tausch des Erneuerungstokens gegen ein neues |

Dazu wie bei jeder Verbindung die IP-Adresse und der User-Agent `DarkbotLauncher/<version>`. Ohne Anmeldung sendet der
Launcher beim Start nichts an DarkBot. Nie gesendet werden Minecraft- und Microsoft-Zugangsdaten, Instanzen, Mods und
Logs.

## Die Seite „DarkBot“

Zeigt Konto und Rolle, den Status je Plattform, die eigenen Bots, die letzten Meldungen und alle angemeldeten Geräte.

- Alles kommt frisch von DarkBot. Was DarkBot nicht meldet, heißt „Unbekannt“, nie „Offline“.
- Fällt ein Teil aus, bleiben die anderen stehen. Ist schon das Konto nicht zu lesen (kein Netz, Wartung, Bremse),
  steht dort der Grund statt alter Werte. Bei der Bremse fragt der Launcher erst wieder, wenn die Wartezeit um ist.
- Minimiert, im Tray oder auf einer anderen Seite fragt der Launcher nicht nach.

## Regeln der Sitzung

- Es wird immer nur einmal gleichzeitig erneuert. Das neue Erneuerungstoken ist gesichert, bevor das neue Zugriffstoken
  zum ersten Mal benutzt wird. Ging die Antwort verloren, nimmt DarkBot das alte noch einmal an.
- Kein Netz, Wartung, Bremse und Ausfälle melden nie ab. Das tut nur eine klare Antwort von DarkBot (Sitzung beendet,
  abgelaufen oder aus Sicherheitsgründen geschlossen) oder ein gelöschter Eintrag im Schlüsselbund. Der Launcher sagt,
  was es war.
- Abmelden geht auch ohne Verbindung. Das Gerät steht dann bei DarkBot noch in der Liste und lässt sich dort beenden.
- Ein gesperrter oder fehlender Schlüsselbund meldet niemanden ab. „Erneut versuchen“ sieht neu nach, ohne Neustart. Ist
  er wieder da, zieht alles dorthin um, was bis dahin nur im Arbeitsspeicher lag, auch bei den Minecraft-Konten. Von
  allein sieht der Launcher nicht nach, denn dabei kann ein Dialog zum Entsperren aufgehen.
- Bleibt der Schlüsselbund weg, geht „Hier trotzdem abmelden“. Das Token bleibt dann darin liegen, und das Gerät kann bei
  DarkBot in der Liste stehen bleiben. Das sagt der Launcher vorher.
- Beim Schließen, auch für ein Update, meldet der Launcher bei DarkBot ab, was nur im Arbeitsspeicher liegt: ein Konto ohne Schlüsselbund und
  eine Anmeldung ohne Ja. Darauf wartet er höchstens 3 Sekunden. Bestätigt DarkBot das Ende des Kontos nicht, sagt der
  nächste Start, dass es dort noch in der Geräteliste stehen kann. Was im Schlüsselbund liegt, bleibt angemeldet.
- Rollen vergibt nur der Server: `nutzer` → user, `team` → moderator, `owner` → owner. Sie steuern hier nur die Anzeige.
- Ein Konto ohne bestätigte E-Mail oder ohne verlangte zweistufige Anmeldung bleibt angemeldet, sieht aber keine Daten,
  bis das nachgeholt ist. Der Knopf „Zu deinem DarkBot-Konto“ öffnet dafür `https://dark-bot.eu/app/konto.html`. „Kein
  Bot zugeordnet“ ist ein normaler Zustand, kein Fehler.

## Für Entwickler

| Datei | Was |
|---|---|
| `crates/dbl-darkbot/src/config.rs` | Feste Adresse der API und der Seiten im Browser, sonst nirgends |
| `crates/dbl-darkbot/src/api.rs` | Anfragen, Wiederholungen, Übersetzung der Absagen |
| `crates/dbl-darkbot/src/login.rs` | Beide Wege, zweiter Schritt, „Bist du das?“, Abbruch |
| `crates/dbl-darkbot/src/service.rs` | Sitzung, Erneuern, Abmelden, Lesen |
| `crates/dbl-darkbot/src/view.rs`, `error.rs` | Was die Oberfläche bekommt; alle Fehlercodes in `ALL_CODES` |
| `apps/launcher/src-tauri/src/darkbot.rs` | Tauri-Befehle und Ereignisse |
| `apps/launcher/src/lib/darkbot.ts` | Dieselben Befehle mit Typen für die Oberfläche |
| `apps/launcher/src/stores/darkbotLogin.ts` | Die laufende Anmeldung |
| `apps/launcher/src/pages/DarkBot.tsx`, `src/components/Darkbot*.tsx` | Die Seite „DarkBot“ |
| `apps/launcher/src/App.tsx` (`useDarkbot`) | Ereignisse empfangen, Rolle setzen und wieder nehmen |

- **Anmelden:** `darkbot_login_browser()`, `darkbot_login_code(code, consent)`, `darkbot_login_second(attemptId, input)`
  liefern `{ attemptId, step }` mit `step.kind` = `browser`, `second` oder `confirm`. Dazu
  `darkbot_login_open_browser(attemptId)`, `darkbot_login_confirm(attemptId)` und `darkbot_login_cancel(attemptId?)`,
  das wie `darkbot_logout` mit `{ confirmed }` sagt, ob DarkBot das Ende bestätigt hat.
- **Konto:** `darkbot_state()` (ohne Netz), `darkbot_overview()`, `darkbot_messages(before?)`,
  `darkbot_messages_read(ids?)` (höchstens 100 IDs, ohne: alle), `darkbot_devices()`, `darkbot_device_end(deviceId)`,
  `darkbot_logout(anyway)` (`anyway`: auch ohne Schlüsselbund), `darkbot_keychain_retry()`, `darkbot_open_page(page)` mit
  `privacy`, `terms` oder `account`.
- **Ereignisse:** `darkbot-login` (nächster Schritt), `darkbot-login-failed` (Versuch vorbei), `darkbot-changed`
  (`darkbot_state` neu lesen).
- Zeiten sind Unix-Sekunden. Fehler tragen `code`, `retryable`, `retryAfter` (Bremse), `notice` (Satz von DarkBot) und
  `reason` (warum abgemeldet).

```bash
cargo test -p dbl-darkbot      # Attrappe auf 127.0.0.1, kein Internet
# Gegen eine echte DarkBot-API auf diesem Rechner (nie gegen dark-bot.eu); der Code kommt dort aus \login:
DBL_TEST_API=http://127.0.0.1:PORT/api/app/v1 DBL_TEST_CODE=DARK-XXXX-XXXX \
  cargo test -p dbl-darkbot --test online -- --ignored --nocapture
```
