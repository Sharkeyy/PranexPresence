# <img src="assets/pranex-presence.png" width="48" height="48" alt=""> PranexPresence

PranexPresence zeigt deinen Spielstatus in **PranexWorld DW3 Online** als
Discord Rich Presence im Windows-System-Tray oder lokal in der Konsole an. Das
inoffizielle Community-Projekt ist unabhängig vom Spielteam.

**Phase 4** · Windows 10/11 x64 · Portable EXE ohne Konsolenfenster · Discord
ist standardmäßig ausgeschaltet. Die gemeinsame Application ID ist bereits enthalten.

Das [transparente Logo](assets/pranex-presence.png), das
[Windows-Symbol](assets/pranex-presence.ico) und die
[Discord-Grafik](assets/discord.png) liegen im Ordner `assets`.

## Schnellstart (System-Tray)

Öffne die Discord-Desktop-App und melde dich an. Starte anschließend die
portable Release-EXE per Doppelklick (kein Rust erforderlich):

```text
target\release\pranex-presence.exe
```

1. PranexPresence startet ohne Konsolenfenster und legt sein Symbol im
   Windows-Infobereich (System-Tray, unten rechts neben der Uhr) ab. Ein
   Single-Instance-Schutz verhindert versehentlich doppelt gestartete Instanzen.
2. Klicke (links oder rechts) auf das Tray-Symbol und aktiviere
   **Discord Rich Presence**. Die Einstellung wird automatisch in `config.toml`
   neben der EXE gespeichert.
3. Im Untermenü **Anzeige** kannst du Standort, Kampf, Party & Co-op,
   Team (standardmäßig aus) und Spielzeit jederzeit direkt umschalten.
   Änderungen greifen sofort.
4. Starte das Spiel wie gewohnt. Solange nur der Launcher läuft, wartet die App.
   Sobald der Spielclient läuft, setzt PranexPresence den Status und entfernt
   ihn beim Spielende oder über **Beenden** im Tray-Menü automatisch wieder.

Du kannst die App auch während einer laufenden Partie öffnen. Sie rekonstruiert
einmal den letzten bekannten Zustand aus der aktuellen `Player.log`.
Bei einer unterbrochenen Discord-Verbindung versucht sie während des Spiels
alle zehn Sekunden, die Verbindung wiederherzustellen. Die Zeit läuft ab
dem ursprünglichen Start des Spielclients weiter.

### Startoptionen

| Option | Verhalten |
| --- | --- |
| Ohne Argumente | Startet im Windows-System-Tray (Standard). Ohne `config.toml` bleibt Discord zunächst aus. |
| `--discord` | Startet im System-Tray mit aktiviertem Discord für diese Sitzung. |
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
**PranexWorld DW3 Online** (über das RPC-Feld `name`, optional in `config.toml`
anpassbar). Das Logo zeigt beim Hovern ebenfalls `PranexWorld DW3 Online`. Die
beiden Textzeilen wechseln je nach Spielsituation. Die Spielzeit berechnet
Discord anhand der übermittelten Startzeit.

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

Für den portablen Betrieb liegt die optionale Datei `config.toml` direkt
**neben `pranex-presence.exe`** (alternativ im Arbeitsverzeichnis, falls dort
bereits eine `config.toml` vorhanden ist). Änderungen über das Tray-Menü werden
automatisch gespeichert. Über **Konfiguration öffnen** und **Konfiguration neu
laden** im Tray-Menü kannst du erweiterte Optionen im Editor bearbeiten und
ohne Neustart übernehmen. Eine kommentierte Vorlage findest du in
[config.example.toml](config.example.toml).

| Einstellung | Standard | Bedeutung |
| --- | --- | --- |
| `debug` | `false` | Mit `true` werden Spielzustände im Konsolenmodus auch ohne `--debug` lokal angezeigt. |
| `log_path` | automatisch | Optionaler Pfad zur aktuellen `Player.log`. Verwende einfache Anführungszeichen für Windows-Pfade. |

Ohne eigenen Pfad sucht die App im aktuellen Windows-Profil nach dieser Datei.

```text
%USERPROFILE%\AppData\LocalLow\PranexWorld\PranexWorld DW3 Online\Player.log
```

Wenn die App auf die Datei wartet, prüfe, ob der Client läuft und in diese
Datei schreibt. Eine ältere Datei wird beim Spielstart zurückgestellt, bis
ein aktueller Zeitstempel oder eine Änderung erkennbar ist. Windows kann den
Zeitstempel bei einer offenen Datei verzögert aktualisieren. Die vorherige
Sitzung aus `Player-prev.log` wird im Live-Modus nie automatisch eingelesen.

### Discord konfigurieren

Für den automatischen Discord-Status genügt der Schalter im Tray-Menü oder
dieser Abschnitt in `config.toml` (allgemeine Einstellungen stehen vor `[discord]`):

```toml
[discord]
enabled = true
```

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

Die vier Anzeigeoptionen betreffen ausschließlich die Discord-Ausgabe.
Das Standardlogo gilt nur für die gemeinsame Application ID.
Verwende nur öffentliche Links ohne Zugangsdaten oder persönliche Parameter.
Für die Integration brauchst du weder ein Bot-Token noch ein Client Secret.

### Wenn kein Status erscheint

```powershell
.\target\release\pranex-presence.exe --check-discord
```

Bei Verbindungsproblemen prüfe, ob die Desktop-App im selben Windows-Konto
läuft und du angemeldet bist. Der Browser allein reicht für die
[lokale Discord-Verbindung](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence)
unter Windows nicht aus. Nach erfolgreichem Test starte PranexPresence mit
`--discord --debug` und prüfe die Aktivitätsfreigabe in Discord.

## Arbeitsweise und Datenschutz

- Die App prüft die Prozessliste einmal pro Sekunde und schläft dazwischen ohne
  Busy-Loop. Für die Startzeit verwendet sie nur eine
  [eingeschränkte Windows-Prozessabfrage](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes).
  Sie benötigt keine Administratorrechte, schreibt keine Windows-Registry-Einträge
  und erfordert keinen festen Installationspfad.
- Die App öffnet die Logdatei nur lesend und gibt sie nach jeder Abfrage frei.
  Sie merkt sich die Leseposition, prüft die Datei-ID und vergleicht bis zu
  128 Bytes am letzten Lesepunkt. Nach einem erkannten Austausch oder Leeren
  baut sie den Zustand neu auf. Sonst verarbeitet sie nur hinzugekommene Daten.
- Die App wartet auf vollständige Zeilen mit LF oder CRLF. Unterstützt werden
  UTF-8, UTF-16 mit BOM und Windows-1252 als Rückfall bei ungültigem UTF-8.
  Zeilen über 64 KiB werden übersprungen.
- Für die [Discord-Kommunikation](https://docs.discord.com/developers/topics/rpc)
  verwendet die App eine lokale Windows-Pipe. Bei aktivierter Rich Presence
  erhält Discord den Spielstatus mit den ausgewählten Feldern. Es werden
  keine Logzeilen, Dateipfade oder Konsolenausgaben übermittelt. PranexPresence
  betreibt keine eigenen Server und erhebt keine Telemetrie. Teile für
  Fehlerberichte ausschließlich anonymisierte Beispiele.
- Die App verändert weder Spiel noch Launcher, liest keinen Spielspeicher und
  greift nicht in den Netzwerkverkehr ein. Eine offizielle Freigabe durch die
  Spielentwickler liegt nicht vor. Eine Anti-Cheat-Garantie gibt es daher nicht.

## Aus dem Quellcode bauen

Du benötigst Rust Stable für `x86_64-pc-windows-msvc` und die Visual Studio
Build Tools mit C++-Werkzeugen und Windows SDK. Der folgende Befehl erzeugt
die portable Release-EXE (ohne Konsolenfenster) mit den in `Cargo.lock`
festgehaltenen Versionen.

```powershell
cargo build --release --locked
```

Die EXE liegt danach unter `target\release\pranex-presence.exe`. Während der
Entwicklung kannst du die App auch ohne separaten Release-Build ausführen.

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

## Nächste Schritte

In Phase 5 sind optionale grafische Einstellungen, dynamische Bilder für
Kämpfe/Karten, Mehrsprachigkeit (DE, EN, ES, PT) sowie automatisierte
GitHub-Releases vorgesehen.
