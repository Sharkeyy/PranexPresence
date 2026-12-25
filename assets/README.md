# PranexPresence – Logo

| Datei | Verwendung |
| --- | --- |
| [pranex-presence.png](pranex-presence.png) | Transparentes Original (1024 × 1024 RGBA) für die README und als Vorlage für die UI-Logos |
| [discord.png](discord.png) | Quadratisches Discord-Icon mit dunklem Hintergrund und Platz für einen runden Zuschnitt, 1024 × 1024 Pixel |
| [pranex-presence.ico](pranex-presence.ico) | Symbol der Windows-EXE in 16, 20, 24, 32, 40, 48, 64, 96, 128 und 256 Pixeln, auch für Fenster und System-Tray |

## Discord einrichten

Bei der gemeinsamen Application ID zeigt PranexPresence automatisch das große
Logo `presence_large` mit dem Tooltip `PranexWorld DW3 Online`. Mit
`large_image = ""` unter `[discord]` lässt sich das Bild deaktivieren. Ein
kleines Zusatzbild (`small_image`) ist optional und standardmäßig aus.

Für eine eigene Discord-Anwendung (oder beim Aktualisieren des Logos im Portal)
lassen sich das App-Symbol und die große Grafik im
[Discord Developer Portal](https://discord.com/developers/applications)
getrennt festlegen.

1. Öffne deine Anwendung und lade unter **General Information → App Icon**
   die Datei `discord.png` hoch. Speichere die Änderung.
2. Für eine explizite [Rich-Presence-Grafik](https://docs.discord.com/developers/discord-social-sdk/development-guides/setting-rich-presence#uploading-assets)
   lade dieselbe Datei unter **Rich Presence → Art Assets** hoch. Verwende
   den Schlüssel `presence_large`.
3. Bei einer eigenen Anwendung trage in der lokalen `config.toml` unter
   `[discord]` deine `application_id` und `large_image = "presence_large"` ein.
   Starte PranexPresence anschließend neu.

## Herkunft

Das eigenständige, im klassischen Anime-RPG-/Digimon-Stil gestaltete 3D-**P**
mit goldgelben Facetten, violett-blauen Seiten, Cyan-Kern und digitalen
Pixel-Würfeln wurde als quadratische Discord-Grafik generiert. Das transparente
PNG und das mehrstufige Windows-ICO wurden daraus mit Python/Pillow freigestellt
und skaliert. Für einen normalen Cargo-Build sind die fertigen Dateien im
Repository ausreichend.

<details>
<summary>Prompt für das Ausgangsmotiv</summary>

```text
Generate a square 1024x1024 app icon logo featuring ONLY a single stylized capital letter "P" that fuses classic Digimon anime emblem energy with a sleek modern dark-mode palette (deep violet, electric cyan, and golden-yellow highlights).

Design brief:
- Subject: One bold, punchy, dynamic uppercase letter "P" with heroic anime-RPG proportions and sharp angular bevels. No other letters, no words, no monsters, no characters.
- Lettering style: Chunky 3D cel-shaded anime game-logo style — thick dark outline, sharp faceted golden-yellow primary front bevels paired with deep electric-violet and royal-blue side extrusions/shadows, plus crisp bright white-yellow anime gloss streaks.
- Digital accents: A glowing bright neon-cyan digital power core inside the P's counter (styled like a clean digital pixel-ring / online presence indicator), and 3 crisp small glowing cyan/gold pixel cubes breaking off cleanly from the upper-right corner like digital data.
- Composition: Centered optically, occupying about 65% of the square canvas with safe margins (~17% on all sides) for circular Discord cropping and high readability at tiny Windows taskbar/tray sizes.
- Background: Deep dark obsidian-indigo (#0C0A1D) with a soft subtle purple-cyan aura directly behind the P, fading smoothly into the dark edges.
- Strict exclusions: No text other than the single letter P, no wordmark, no official copyrighted marks, no border frame, no mockup, no watermark, no cluttered micro-details.
```

</details>
