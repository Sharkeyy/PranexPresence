# PranexPresence

PranexPresence ist eine geplante Windows-App in Rust für Discord Rich Presence
in PranexWorld DW3 Online. Das Projekt ist unabhängig vom Spielteam.

## Geplanter Funktionsumfang

- Die Spielzeit beginnt mit dem Spielclient. Der Launcher zählt nicht mit.
- Die App liest neue Einträge aus `Player.log` und zeigt auf Wunsch den
  aktuellen Ort oder den Kampfstatus an.
- Beim Beenden des Spiels entfernt die App ihren Status aus Discord.

## Datenschutz

Die App soll ausschließlich ausgewählte Statusfelder an den lokalen
Discord-Client senden. Rohdaten aus dem Log und Zugangsdaten bleiben privat.
Es sind keine Änderungen am Spiel, Speicherzugriffe oder Eingriffe in die
Netzwerkverbindung vorgesehen.

## Stand

Projektvorbereitung. Es gibt noch keine ausführbare Version.
