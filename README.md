# <img src="assets/pranex-presence.png" width="48" height="48" alt=""> PranexPresence

PranexPresence ist ein inoffizieller Windows-Companion von **Sharkey** für
**PranexWorld DW3 Online** mit moderner Dark-Mode-Oberfläche, Discord Rich
Presence, System-Tray und eingebauten Guides – komplett unabhängig vom
Spielteam und ohne Eingriffe in das Spiel.

**Phase 5** · Windows 10/11 x64 · Tauri-v2-Desktop-App (WebView2) · Portable EXE
ohne Konsolenfenster · Discord ist standardmäßig ausgeschaltet. Die gemeinsame
Application ID ist bereits enthalten.

Das [transparente Logo](assets/pranex-presence.png), das
[Windows-Symbol](assets/pranex-presence.ico) und die
[Discord-Grafik](assets/discord.png) liegen im Ordner `assets`.

## Schnellstart (Desktop-App & System-Tray)

Öffne die Discord-Desktop-App und melde dich an. Starte anschließend die
portable Release-EXE per Doppelklick (kein Rust und kein Node.js erforderlich):

```text
target\release\pranex-presence.exe
```

1. **Dashboard:** Zeigt eine **Live-Discord-Vorschau**, den aktuellen Spiel- und
   Verbindungsstatus sowie Schnellschalter für alle Anzeigeoptionen. Aktiviere
   dort oben rechts **Discord Rich Presence** – die Einstellung wird automatisch
   unter `%APPDATA%\PranexPresence\config.toml` gespeichert, sodass neben der
   EXE keine Dateien entstehen.
2. **Einstellungen:** Alle Optionen (Standort, Kampf, Party & Co-op, Team,
   Spielzeit, Aktivitätstitel, Profil-Buttons, eigene Application ID,
   Asset-Schlüssel und eigener `Player.log`-Pfad) lassen sich bequem per UI
   konfigurieren und direkt gegen Discord testen.
3. **Guides:** Durchsuchbare Markdown-Guides mit Kategorie-Filtern, Abhak-Fortschritt,
   Tabellen und Hinweisboxen. Eigene `.md`-Dateien können einfach im Ordner
   `%APPDATA%\PranexPresence\guides\` abgelegt (per **Guides-Ordner öffnen**)
   und über **Neu laden** sofort angezeigt werden.
4. **Sparsamer System-Tray:** Beim Schließen des Fensters (`X`) wird die
   WebView2-Oberfläche vollständig freigegeben und PranexPresence läuft
   ressourcenschonend im Windows-Infobereich (System-Tray) weiter. Ein
   Linksklick auf das Tray-Symbol öffnet das Fenster jederzeit wieder;
   **Beenden** im Tray-Menü oder in der Seitenleiste entfernt den Discord-Status
   und beendet die App vollständig.

Du kannst die App auch während einer laufenden Partie öffnen. Sie rekonstruiert
einmal den letzten bekannten Zustand aus der aktuellen `Player.log`.
Bei einer unterbrochenen Discord-Verbindung versucht sie während des Spiels
alle zehn Sekunden, die Verbindung wiederherzustellen. Die Zeit läuft ab
dem ursprünglichen Start des Spielclients weiter.

### Startoptionen

| Option | Verhalten |
| --- | --- |
| Ohne Argumente | Öffnet die Desktop-Oberfläche mit System-Tray (Standard). |
| `--tray` | Startet direkt minimiert im Windows-System-Tray. |
| `--discord` | Öffnet die Oberfläche mit aktiviertem Discord für diese Sitzung. |
| `--discord --tray` | Startet minimiert im System-Tray mit aktiviertem Discord. |
| `--discord --debug` | Konsolenmodus mit Discord und ausführlicher lokaler Live-Ausgabe. |
| `--debug` | Konsolenmodus ausschließlich mit lokaler Anzeige (ohne Discord). |
| `--check-discord` | Prüft die Discord-Verbindung und Application ID ohne Statusänderung. |
| `--replay DATEI` | Wertet eine Logdatei einmal lokal aus. Ignoriert `config.toml`. |
| `--help` | Zeigt die Hilfe an. |

Für die Fehlersuche in PowerShell:

```powershell
.\target\release\pranex-presence.exe --discord --debug
```

### Was Discord anzeigt

Als Aktivitätstitel sendet PranexPresence standardmäßig
**PranexWorld DW3 Online** (über das RPC-Feld `name`, in den Einstellungen oder
in `config.toml` anpassbar). Das Logo zeigt beim Hovern ebenfalls
`PranexWorld DW3 Online`. Die beiden Textzeilen wechseln je nach Spielsituation.
Die Spielzeit berechnet Discord anhand der übermittelten Startzeit.

| Situation | Erste Textzeile | Zweite Textzeile |
| --- | --- | --- |
| Spiel läuft, Karte noch unbekannt | *(leer, Titel zeigt bereits den Spielnamen)* | Party / Team *(falls aktiv)* |
| Erkundung | Central Sector — Central Park | `In a Party` / `In a Party (2)` *(falls in Party)* · Team *(optional)* |
| Solo-Kampf | Fighting Tapirmon | Central Sector — Central Park |
| Co-op-Kampf | Co-op Fighting Tapirmon | Central Sector — Central Park |

Ohne erkennbaren Gegner steht dort `In battle` bzw. im Co-op
`Co-op battle (2 players)`. Nach einem Kampf kehrt die Anzeige zur Erkundung
zurück. Das Ergebnis ist nur in der lokalen Debug-Konsole sichtbar. Bei einem
fehlenden oder unlesbaren Log bleibt der Spielname als allgemeine Angabe erhalten.

### Ausprobieren ohne Spiel

Die mitgelieferte Beispieldatei enthält eine erfundene Partie. Der folgende
Befehl zeigt zehn Zustandsänderungen, darunter einen Sieg und eine Niederlage,
und beendet sich anschließend.

```powershell
.\target\release\pranex-presence.exe --replay tests\fixtures\session.txt
```

In der vierten Zeile ist der Gegner bereits bekannt.

```text
[4] Central Sector — Central Park | Kampf gegen Tapirmon | Team (letzter Stand): Veemon Lv. 3, Guilmon Lv. 2, Agumon Lv. 2
```

## Guides & Fortschritt

Die eingebauten deutschen Guides zu allen 13 Digimon (inkl. Übersicht und
DRI-Tipps) liegen im Ordner [`guides/`](guides/). Jeder Digimon-Guide lässt
sich direkt in der App als **erledigt abhaken** – der Fortschritt wird automatisch
unter `%APPDATA%\PranexPresence\guides-progress.json` gespeichert. Zusätzlich lädt
PranexPresence alle `.md`-Dateien aus `%APPDATA%\PranexPresence\guides\`; neue
Dateien erscheinen nach einem Klick auf **Neu laden** sofort in der App, und
Dateien mit identischem Dateinamen überschreiben den jeweiligen eingebauten Guide.

## Was die Anzeige bedeutet

| Feld | Quelle und Grenzen |
| --- | --- |
| Spielzeit | Windows-Startzeit von `PranexWorld-DW3.exe`. Die Zeit erscheint bei einer Statusänderung. |
| Gebiet und Karte | `[cartel]` nennt einen Sektor oder eine Stadt und die Karte. `[minimapa]` kann den Kartennamen ergänzen. Bei einer neuen Karte ohne bekanntes Gebiet bleibt das Gebiet leer. |
| Team und Level | `[campo] partida` und `[puente]` liefern Team-Snapshots (u. a. beim Spielstart und nach Kämpfen) und sind standardmäßig **ausgeschaltet**. Nach einem gemeldeten Teamwechsel ohne Levelangaben verschwindet die alte Liste bis zum nächsten Snapshot. |
| Party und Co-op | `[d-terminal] estado Party` erkennt eine aktive Party, `[menu]` und andere lokale `[d-terminal]`-Zustände das Verlassen. Party-Größe und Co-op-Kämpfe stammen aus `[pelea]` und `[escena]` – fremde Spielernamen werden weder gespeichert noch an Discord gesendet. |
| Kampf und Gegner | `[pelea]` meldet Kampfbeginn, Co-op-Modus, Arena und Gegner. Bei mehreren Gegnern bleibt der aktive Gegner unbestimmt. |
| Ergebnis | Sieg und Niederlage werden aus der Abschlussmeldung erkannt. JSON und Text für dasselbe Ergebnis führen zu einer einzigen Änderung. |

Die Erkennung stützt sich auf die bisher beobachteten spanischen Logmeldungen.
Andere Spielversionen oder Sprachen können abweichen. Unbekannte Zeilen werden
übersprungen. Die App berechnet keine Level aus EXP und übernimmt keine
Kampfformen als dauerhaftes Team.

## Lokale Einstellungen

Standardmäßig speichert PranexPresence alle Nutzerdaten sauber im Windows-Profil
unter `%APPDATA%\PranexPresence\` (`config.toml`, `guides-progress.json` und
optional `guides\`) – du brauchst also sichtbar **nur eine einzelne
`pranex-presence.exe`**. Falls du bewusst einen portablen Ordner nutzen
möchtest, lege einfach eine eigene `config.toml` direkt neben die EXE (dann
werden alle Daten stattdessen dort abgelegt). Änderungen in der Oberfläche
werden automatisch gespeichert. Eine kommentierte Vorlage findest du in
[config.example.toml](config.example.toml).

| Einstellung | Standard | Bedeutung |
| --- | --- | --- |
| `debug` | `false` | Mit `true` werden Spielzustände im Konsolenmodus auch ohne `--debug` lokal angezeigt. |
| `log_path` | automatisch | Optionaler Pfad zur aktuellen `Player.log`. Verwende einfache Anführungszeichen für Windows-Pfade. |

Ohne eigenen Pfad sucht die App im aktuellen Windows-Profil nach dieser Datei.

```text
%USERPROFILE%\AppData\LocalLow\PranexWorld\PranexWorld DW3 Online\Player.log
```

### Discord konfigurieren

Alle Optionen lassen sich im Tab **Einstellungen** oder direkt in `config.toml`
unter `[discord]` setzen:

| Feld unter `[discord]` | Standard | Bedeutung |
| --- | --- | --- |
| `enabled` | `false` | Discord beim Start aktivieren. |
| `application_id` | `"1584139893821673604"` | Gemeinsame öffentliche ID. Eigene IDs als Zeichenkette eintragen. |
| `activity_name` | `"PranexWorld DW3 Online"` | Angezeigter Aktivitätstitel in Discord (2–128 Zeichen). Mit `activity_name = ""` nutzt Discord stattdessen den App-Namen aus dem Developer Portal. |
| `show_location` | `true` | Gebiet und Karte anzeigen, auch in Kämpfen. |
| `show_team` | `false` | Optional: letzten bekannten Teamstand mit Leveln anzeigen. |
| `show_battle` | `true` | Kampfstatus und erkannten Gegner anzeigen. |
| `show_party` | `true` | Party-Status (`In a Party`) und Co-op-Kämpfe anzeigen (ohne fremde Spielernamen). |
| `show_elapsed` | `true` | Startzeit des Spielclients an Discord übermitteln. |
| `large_image` | `"presence_large"` | Das Logo erscheint bei der gemeinsamen Application ID automatisch (Tooltip `PranexWorld DW3 Online`). Ein eigener Asset-Schlüssel ersetzt es. Mit `large_image = ""` deaktivierst du das Bild. |
| `small_image` | aus | Optionaler Discord-Asset-Schlüssel für ein kleines Zusatzsymbol. |
| `website_url`, `discord_url` | aus | Optionale öffentliche HTTPS-Links für die Buttons „Website“ und „Discord“. |

## Arbeitsweise und Datenschutz

- Die App prüft die Prozessliste einmal pro Sekunde und schläft dazwischen ohne
  Busy-Loop. Für die Startzeit verwendet sie nur eine
  [eingeschränkte Windows-Prozessabfrage](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes).
  Sie benötigt keine Administratorrechte, schreibt keine Windows-Registry-Einträge
  und erfordert keinen festen Installationspfad.
- Die Oberfläche nutzt das in Windows 10/11 integrierte WebView2 mit strikter
  Content-Security-Policy (`default-src 'self'`) und lädt keinerlei externe
  Skripte, Schriftarten oder Tracker.
- Die App öffnet die Logdatei nur lesend und gibt sie nach jeder Abfrage frei.
  Sie merkt sich die Leseposition, prüft die Datei-ID und vergleicht bis zu
  128 Bytes am letzten Lesepunkt.
- Für die [Discord-Kommunikation](https://docs.discord.com/developers/topics/rpc)
  verwendet die App eine lokale Windows-Pipe. Es werden keine Logzeilen,
  Dateipfade oder Konsolenausgaben übermittelt. PranexPresence betreibt keine
  eigenen Server und erhebt keine Telemetrie.
- Die App verändert weder Spiel noch Launcher, liest keinen Spielspeicher und
  greift nicht in den Netzwerkverkehr ein. Eine offizielle Freigabe durch die
  Spielentwickler liegt nicht vor. Eine Anti-Cheat-Garantie gibt es daher nicht.

## Aus dem Quellcode bauen

Du benötigst Rust Stable für `x86_64-pc-windows-msvc` und die Visual Studio
Build Tools mit C++-Werkzeugen und Windows SDK. Das Frontend besteht aus reinem
HTML, CSS und ES-Modulen unter `ui/` – Node.js wird **nicht** benötigt.

```powershell
cargo build --release --locked
```

Die fertige portable EXE liegt danach unter `target\release\pranex-presence.exe`.

```powershell
cargo run -- --replay tests\fixtures\session.txt
cargo run -- --debug
cargo run -- --check-discord
cargo run -- --discord --debug
```

### Qualitätsprüfungen

```powershell
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```

Die automatischen Tests verwenden synthetische Daten, temporäre Dateien und
eine simulierte Discord-Verbindung. Sie verändern keinen Discord-Status.
Die Windows-Prozessabfrage und der Single-Instance-Mutex werden am laufenden
Testprogramm geprüft.
