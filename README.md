# PranexPresence

PranexPresence zeigt den Spielstatus von **PranexWorld DW3 Online** lokal in
einer Windows-Konsole an. Das inoffizielle Community-Projekt ist unabhängig
vom Spielteam. Die spätere Discord Rich Presence soll auf diesem Spielstatus
aufbauen.

**Stand der Phasen 1 und 2** · Windows 10/11 x64 · Keine Discord-Verbindung,
keine Application ID und keine Registrierung erforderlich.

## Schnellstart

Öffne PowerShell im Projektordner. Wenn die EXE bereits gebaut ist, kannst
du sie direkt starten. Zum Ausführen brauchst du kein Rust.

```powershell
.\target\release\pranex-presence.exe --debug
```

1. Starte das Spiel wie gewohnt. Solange nur der Launcher läuft, wartet die App.
2. Betritt eine Karte oder beginne einen Kampf. Die Konsole zeigt Änderungen
   mit der seit dem Start des Spielclients verstrichenen Zeit an.
3. Beende das Spiel. Die App verwirft den Zustand und wartet auf den nächsten
   Start. Mit **Strg+C** beendest du PranexPresence.

Du kannst die App auch während einer laufenden Partie öffnen. Sie rekonstruiert
einmal den letzten bekannten Zustand aus der aktuellen `Player.log`.
Ohne `--debug` meldet sie standardmäßig nur den Betriebsstatus und Fehler.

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
| `debug` | `false` | Mit `true` werden Spielzustände auch ohne `--debug` angezeigt. |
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
- Die Konsole zeigt nur ausgewählte Felder. Es gibt keine Telemetrie, keine
  externen Server und keine Weitergabe von Rohdaten. Teile für Fehlerberichte
  ausschließlich anonymisierte Beispiele.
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
```

### Qualitätsprüfungen

```powershell
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```

Die Tests verwenden synthetische Daten und temporäre Dateien. Die
Windows-Prozessabfrage wird am laufenden Testprogramm geprüft.

## Nächste Schritte

Phase 3 ergänzt Discord IPC, die Application ID, Wiederverbindung und das
Entfernen des Status bei Spielende. Tray-Menü, optionaler Autostart und
grafische Einstellungen folgen in späteren Phasen.
