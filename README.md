# <img src="assets/pranex-presence.png" width="48" height="48" alt=""> PranexPresence

PranexPresence zeigt deinen Spielstatus in **PranexWorld DW3 Online** als
Discord Rich Presence oder lokal in einer Windows-Konsole an. Das
inoffizielle Community-Projekt ist unabhängig vom Spielteam.

**Phase 3** · Windows 10/11 x64 · Discord ist standardmäßig ausgeschaltet.
Die gemeinsame Application ID ist bereits enthalten.

Das [transparente Logo](assets/pranex-presence.png), das
[Windows-Symbol](assets/pranex-presence.ico) und die
[Discord-Grafik](assets/discord.png) liegen im Ordner `assets`.

## Schnellstart

Öffne die Discord-Desktop-App und melde dich an. Starte die bereits gebaute
EXE in PowerShell im Projektordner. Zum Ausführen brauchst du kein Rust.

```powershell
.\target\release\pranex-presence.exe --discord --debug
```

1. Starte das Spiel wie gewohnt. Solange nur der Launcher läuft, wartet die App.
2. Sobald der Spielclient läuft, setzt PranexPresence den Status. Die Meldung
   `Discord verbunden. Rich Presence bestätigt.` bedeutet, dass Discord
   die Aktualisierung angenommen hat. Wer sie sehen kann, hängt von deinen
   Discord-Einstellungen zur Aktivitätsfreigabe ab.
3. Wechsle die Karte oder starte einen Kampf. Die Konsole zeigt jede erkannte
   Änderung. Discord bekommt den letzten Stand jeder Abfrage und höchstens
   eine reguläre Aktualisierung alle fünf Sekunden.
4. Beim Spielende entfernt die App ihren Status und wartet auf die nächste
   Partie. **Strg+C** beendet PranexPresence und entfernt den Status ebenfalls.

Du kannst die App auch während einer laufenden Partie öffnen. Sie rekonstruiert
einmal den letzten bekannten Zustand aus der aktuellen `Player.log`.
Bei einer unterbrochenen Discord-Verbindung versucht sie während des Spiels
alle zehn Sekunden, die Verbindung wiederherzustellen. Die Zeit läuft ab
dem ursprünglichen Start des Spielclients weiter.

### Startoptionen

| Option | Verhalten |
| --- | --- |
| Ohne Argumente | Nutzt die lokale Konfiguration. Ohne Konfiguration bleibt Discord aus. |
| `--discord` | Aktiviert Discord für diesen Vorgang. |
| `--discord --debug` | Aktiviert Discord und die ausführliche lokale Anzeige. |
| `--debug` | Zeigt Spielzustände ausschließlich lokal an, auch bei aktiviertem Discord in der Konfiguration. |
| `--check-discord` | Prüft die Verbindung und die Application ID ohne Spiel und ohne Statusänderung. |
| `--replay DATEI` | Wertet eine Datei einmal lokal aus. Ignoriert die Konfiguration. |
| `--help` | Zeigt die Hilfe an. |

### Was Discord anzeigt

Die registrierte Anwendung heißt **PranexPresence**. Die beiden Textzeilen
wechseln je nach Spielsituation. Die Spielzeit berechnet Discord anhand der
übermittelten Startzeit.

| Situation | Erste Textzeile | Zweite Textzeile |
| --- | --- | --- |
| Spiel läuft, Karte noch unbekannt | PranexWorld DW3 Online | Team, falls bekannt |
| Erkundung | Central Sector — Central Park | Veemon Lv. 3 &#124; Guilmon Lv. 2 &#124; Agumon Lv. 2 |
| Kampf | Fighting Tapirmon | Central Sector — Central Park |

Ohne erkennbaren Gegner steht dort `In battle`. Nach einem Kampf kehrt die
Anzeige zur Erkundung zurück. Das Ergebnis ist nur in der lokalen Konsole
sichtbar. Bei einem fehlenden oder unlesbaren Log bleibt der Spielname als
allgemeine Angabe erhalten.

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
| Team und Level | `[campo] partida` liefert eine Momentaufnahme. Ein Aufstieg wird erst mit der nächsten bestätigten Teamliste sichtbar. Nach einem gemeldeten Teamwechsel ohne Levelangaben verschwindet die alte Liste. |
| Kampf und Gegner | `[pelea]` meldet Kampfbeginn, Arena und Gegner. Bei mehreren Gegnern bleibt der aktive Gegner unbestimmt. |
| Ergebnis | Sieg und Niederlage werden aus der Abschlussmeldung erkannt. JSON und Text für dasselbe Ergebnis führen zu einer einzigen Änderung. |

Die Erkennung stützt sich auf die bisher beobachteten spanischen Logmeldungen.
Andere Spielversionen oder Sprachen können abweichen. Unbekannte Zeilen werden
übersprungen. Die App berechnet keine Level aus EXP und übernimmt keine
Kampfformen als dauerhaftes Team.

## Lokale Einstellungen

Die optionale Datei `config.toml` liegt im **Arbeitsverzeichnis**, aus dem du
die App startest. Kopiere dafür [config.example.toml](config.example.toml)
unter diesem Namen. Änderungen greifen beim nächsten Start.

| Einstellung | Standard | Bedeutung |
| --- | --- | --- |
| `debug` | `false` | Mit `true` werden Spielzustände auch ohne `--debug` lokal angezeigt. |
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

Für den automatischen Discord-Status bei jedem Start genügt dieser Abschnitt
in `config.toml`. Die allgemeinen Einstellungen stehen vor `[discord]`.

```toml
[discord]
enabled = true
```

| Feld unter `[discord]` | Standard | Bedeutung |
| --- | --- | --- |
| `enabled` | `false` | Discord bei einem Start ohne Argumente aktivieren. |
| `application_id` | `"1584139893821673604"` | Gemeinsame öffentliche ID. Eigene IDs als Zeichenkette eintragen. |
| `show_location` | `true` | Gebiet und Karte anzeigen, auch in Kämpfen. |
| `show_team` | `true` | Den letzten bekannten Teamstand mit Leveln anzeigen. |
| `show_battle` | `true` | Kampfstatus und erkannten Gegner anzeigen. |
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

- Die App prüft die Prozessliste einmal pro Sekunde. Für die Startzeit
  verwendet sie nur eine [eingeschränkte Windows-Prozessabfrage](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes).
  Sie benötigt keine Administratorrechte und keinen festen Installationspfad.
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
die EXE mit den in `Cargo.lock` festgehaltenen Versionen.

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
Die Windows-Prozessabfrage wird am laufenden Testprogramm geprüft.

## Nächste Schritte

In Phase 4 folgen das Tray-Menü und optionaler Autostart. Grafische
Einstellungen und dynamische Bilder sind für eine spätere Phase vorgesehen.
