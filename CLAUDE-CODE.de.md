# Claude Code mit Konutra3D verbinden

*[English](CLAUDE-CODE.md)* · [Zurück zur README](README.de.md)

Konutra3D hat einen eingebauten MCP-Server. Ist er verbunden, beschreibst du in Claude
Code eine Figur, und Claude formt sie im offenen Editor. Du siehst jeden Schritt im
Fenster und kannst ihn mit `Strg` + `Z` rückgängig machen.

Du brauchst Konutra3D 0.9.0 und [Claude Code](https://code.claude.com/docs) auf demselben
Computer.

Es gibt zwei Wege. Wähle **einen** davon.

## Weg 1: Du öffnest den Editor selbst

1. Konutra3D starten.
2. Unten auf „KI-Agenten“ klicken und „KI-Agenten erlauben“ ankreuzen.
3. Das hier im Terminal eingeben. Einmal genügt:

   ```sh
   claude mcp add --scope user --transport http konutra3d http://127.0.0.1:47163/mcp
   ```

4. `claude` starten.

Beim nächsten Mal sind nur die Schritte 1, 2 und 4 nötig. Schritt 2 entfällt, wenn du das
AppImage mit `--allow-agents` startest.

## Weg 2: Claude öffnet den Editor

Das hier einmal eingeben, mit dem vollständigen Pfad zu deinem AppImage:

```sh
claude mcp add --scope user konutra3d -- "$HOME/Downloads/Konutra3D-0.9.0-x86_64.AppImage" --mcp
```

Das Fenster öffnet sich von selbst, sobald Claude zum ersten Mal ein Werkzeug benutzt.
Die Verbindung ist dabei schon eingeschaltet. Wenn du die Datei verschiebst oder eine neue
Version herunterlädst, entferne die Verbindung (siehe unten) und füge sie mit dem neuen
Pfad wieder hinzu.

## Verbindung prüfen

```sh
claude mcp list
```

Bei Weg 1 und offenem Editor sollte dort `konutra3d … Connected` stehen. In Claude Code
zeigt `/mcp` dasselbe und dazu die Werkzeuge.

## Ausprobieren

Schreib Claude Code zum Beispiel:

- „Mach in Konutra3D eine sportliche Frau um die 30 mit Stupsnase, vollen Lippen und
  kurzen dunklen Haaren.“
- „Sieh dir das Gesicht von der Seite an und mach das Kinn etwas markanter.“
- „Zieh die Figur für eine Hochzeit an und zeig mir ein Bild.“
- „Speichere die Figur als Anna und exportiere sie für Godot in meinen Projektordner.“

Claude Code fragt, bevor es ein Werkzeug benutzt. Du entscheidest, ob du es einmal oder
immer erlaubst.

## Werkzeuge

| Werkzeug | Zweck |
|---|---|
| `get_figure` | Aktuelle Figur lesen |
| `list_options` | Alle Einstellmöglichkeiten lesen |
| `change_figure` | Regler, Look, Hautdetails, Make-up und Kleidung |
| `apply_preset` | Mit einer fertigen Figur beginnen |
| `set_face_shape` | Fertige Formen für Gesicht, Stirn, Nase, Lippen, Kinn und Ohren |
| `set_expression` | Fertige Gesichtsausdrücke |
| `randomize` | Die Figur oder einen Teil davon würfeln |
| `reset_figure` | Von vorn beginnen |
| `undo`, `redo` | Schritte zurücknehmen und wiederholen |
| `set_view` | Kamera, Bewegungen, Kleidung und Farben im Fenster |
| `take_picture` | Bild der Figur für Claude |
| `list_figures`, `open_figure`, `save_figure` | Bibliothek und Dateien |
| `export_glb` | Export für Blender, Godot und andere |

## Wenn es nicht klappt

| Problem | Lösung |
|---|---|
| `Failed to connect` oder `ECONNREFUSED` | Der Editor ist zu oder „KI-Agenten erlauben“ ist nicht angekreuzt. Der Haken muss nach jedem Start neu gesetzt werden |
| Claude kennt die Werkzeuge nicht | In Claude Code `/mcp` eingeben und `konutra3d` neu verbinden, oder Claude Code neu starten |
| „The editor did not answer“ | Das Fenster ist verdeckt oder minimiert. Hol es nach vorn |
| „Nicht möglich“ im Menü „KI-Agenten“ | Wahrscheinlich ist schon ein anderes Fenster von Konutra3D offen. Schließe es |
| `konutra3d` gibt es beim Hinzufügen schon | Erst die alte Verbindung entfernen, siehe unten |
| Claude Code läuft in der Cloud oder auf einem anderen Computer | Es erreicht den Editor nicht. Nimm Claude Code auf dem Computer, auf dem Konutra3D läuft |

## Verbindung entfernen

```sh
claude mcp remove --scope user konutra3d
```

## Sicherheit

- Die Verbindung ist aus, bis du sie erlaubst. Sie endet, wenn das Fenster schließt.
- Sie ist nur von diesem Computer aus erreichbar, nicht aus dem Internet oder für Webseiten.
- Es gibt kein Passwort: Solange sie an ist, kann jedes Programm auf diesem Computer sie
  benutzen.
- Bevor Claude Dateien ersetzt oder ungespeicherte Änderungen verwirft, muss es das extra
  bestätigen und ist angewiesen, dich vorher zu fragen.
