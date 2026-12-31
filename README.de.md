# Konutra3D

*[English](README.md)*

Desktop-App für Linux (Wayland und X11), mit der sich menschliche 3D-Charaktere
formen lassen. Stand: **Meilenstein 15** –
Regler für Körper und Gesicht, direktes Formen mit der Maus, Haut, Make-up und Augen, Haare und Kleidung, Gesichtsausdrücke, Vorlagen,
Zufallsfiguren, Bewegungen, Undo, eine Bibliothek mit Bildern aller Figuren und GLB-Export mit Skelett.
Die Oberfläche gibt es auf Englisch und Deutsch.

![Acht ganz verschiedene Figuren nebeneinander](docs/figures.jpg)

![Ihre Gesichter in Nahansicht](docs/faces.jpg)

| | |
|---|---|
| ![Reiter „Körper“ mit Reglern](docs/body.png) | ![Reiter „Gesicht“ mit Nahansicht des Kopfes](docs/face.png) |
| ![Reiter „Look“ mit Hauttönen und Augen](docs/look.png) | ![Reiter „Kleidung“ mit angezogener Figur](docs/clothes.png) |
| ![Reiter „Mimik“ mit lachender Figur](docs/expression.png) | ![Reiter „Bewegung“ mit rennender Figur](docs/motion.png) |
| ![Menü, das KI-Agenten erlaubt](docs/agents.png) | ![Bibliothek mit einem Bild von jeder Figur](docs/library.png) |

## AppImage

Das AppImage läuft ohne Installation auf Distributionen mit glibc ab 2.31, etwa
Zorin OS 16 und Ubuntu 20.04. Nötig ist eine GPU mit Vulkan-Treiber.

| Datei | Für |
|---|---|
| `Konutra3D-…-x86_64.AppImage` | PCs und Laptops mit Intel- oder AMD-Prozessor |
| `Konutra3D-…-aarch64.AppImage` | ARM-Prozessoren mit 64 Bit |

```sh
chmod +x Konutra3D-*.AppImage
./Konutra3D-*-$(uname -m).AppImage
```

Erscheint eine Meldung zu `libfuse` oder `fusermount`, hilft der Start mit
`--appimage-extract-and-run`. Fehlt der Vulkan-Treiber, installiere
`libvulkan1 mesa-vulkan-drivers`.

Selbst bauen:

```sh
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu
pip install cargo-zigbuild ziglang
packaging/build-appimage.sh x86_64
packaging/build-appimage.sh aarch64
```

## Voraussetzungen

- Rust ab 1.97.1 (<https://rustup.rs>)
- Eine GPU mit Vulkan-Treiber
- Systempakete unter Ubuntu/Debian:

  ```sh
  sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
      libxkbcommon-x11-0 libx11-6 libxcursor1 libxi6 libxrandr2 \
      libvulkan1 mesa-vulkan-drivers
  ```

  `mesa-vulkan-drivers` gilt für AMD und Intel. Bei NVIDIA kommt Vulkan mit dem
  Treiber des Herstellers.

Die Dateidialoge nutzen das Desktop-Portal (`xdg-desktop-portal`, bei GNOME und
KDE vorhanden) oder ersatzweise `zenity`.

## Starten

```sh
git clone https://github.com/Darko-130/konutra3d.git
cd konutra3d
cargo run
```

Unter Wayland lässt sich X11 (XWayland) mit `WAYLAND_DISPLAY= cargo run`
erzwingen.

## Bedienung

Alle Tastenkürzel auf einen Blick: [SHORTCUTS.de.md](SHORTCUTS.de.md)

| Eingabe | Wirkung |
|---|---|
| Am Körper links ziehen | Die eingefärbte Zone formen; ein Hinweis nennt die Regler. Nicht in „Mimik“ und „Bewegung“ |
| Daneben links ziehen oder rechts ziehen | Drehen |
| Mitte ziehen oder Umschalt + ziehen | Verschieben |
| Mausrad | Zoomen |
| `1`–`7` | Ganzer Körper, Gesicht, Oberkörper, Beine, Seite, Rücken, Gesichtsprofil |
| „Körper“ / „Gesicht“ / „Look“ / „Kleidung“ / „Mimik“ / „Bewegung“ | Reiter wechseln, die Kamera fährt mit |
| „Vorlagen“ | Eine von neun fertigen Figuren übernehmen |
| „Zufall“ | Ganze Figur, nur Körper, nur Gesicht, nur Gesichtsausdruck, nur Haut und Augen oder nur Kleidung würfeln |
| „Farben“ aus | Graue Knetfigur ohne Augenbrauen und Wimpern, nur im Editor |
| „Kleidung“ aus | Haare und Kleidung im Editor ausblenden, etwa beim Formen |
| Ein Bild im Reiter „Gesicht“ | Diesem Merkmal eine fertige Form geben |
| Regler ziehen | Form ändern; Zahlen lassen sich auch eintippen |
| Doppelklick auf einen Reglernamen | Regler zurücksetzen |
| `Leertaste` im Reiter „Bewegung“ | Anhalten und weiterspielen |
| „Symmetrisch“ aus | Arme, Beine, Augen, Wangen und Ohren je Seite formen |
| `Strg+Z`, `Strg+Umschalt+Z` oder `Strg+Y` | Rückgängig, Wiederholen |
| `Strg+L` | Bibliothek ein- und ausblenden |
| `Strg+N`, `Strg+S`, `Strg+Umschalt+S` | Neu, Speichern, Speichern als |
| `Strg+O` | Datei aus einem beliebigen Ordner öffnen |
| `Strg+E` | Als GLB exportieren |
| `Strg+G` | Für Godot exportieren |
| „Bereich zurücksetzen“ | Alle Regler eines Bereichs zurücksetzen |
| „KI-Agenten“ ganz unten | KI-Agenten den Editor benutzen lassen |
| „English“ / „Deutsch“ ganz unten | Sprache wechseln |

Bei „Neu“, beim Öffnen einer Figur und beim Schließen fragt der Editor nach, wenn Änderungen noch
nicht gespeichert sind. Vorlagen und Zufall lassen sich rückgängig machen.

Die App startet auf Englisch und merkt sich die gewählte Sprache in
`~/.config/konutra3d/language` (oder unter `$XDG_CONFIG_HOME`).

## Bibliothek

„Bibliothek“ zeigt alle deine Figuren mit Bild, wahlweise den ganzen Körper oder das
Gesicht. Ein Klick öffnet die Figur. Über „…“ oder einen Rechtsklick kannst du sie
duplizieren, umbenennen oder in den Papierkorb legen, aus dem dein Desktop sie
wiederherstellen kann. Du kannst nach Namen suchen und sortieren.

„Speichern“ fragt beim ersten Mal nach einem Namen und legt die Figur in den Ordner
`Konutra3D` bei deinen Dokumenten. Figuren, die du in anderen Ordnern öffnest oder
speicherst, erscheinen ebenfalls in der Bibliothek, und „Figuren hinzufügen …“ holt
mehrere auf einmal dazu. Diese Dateien bleiben, wo sie sind; „Aus der Bibliothek
nehmen“ streicht sie nur von der Liste.

Die Liste der hinzugefügten Figuren steht in `~/.config/konutra3d/library.json`. Die
Bilder liegen in `~/.cache/konutra3d/pictures` und dürfen jederzeit gelöscht werden,
der Editor macht sie bei Bedarf neu.

## KI-Agenten

Schritt für Schritt und mit Hilfe bei Problemen: [CLAUDE-CODE.de.md](CLAUDE-CODE.de.md)

KI-Agenten wie Claude Code können den offenen Editor über das
[Model Context Protocol](https://modelcontextprotocol.io) (MCP) bedienen. Du
beschreibst eine Figur, der Agent stellt die Regler ein, sieht sich Bilder vom
Ergebnis an und verbessert es. Du siehst jeden Schritt im Fenster und kannst ihn
rückgängig machen.

**Bei offenem Editor:** unten auf „KI-Agenten“ klicken und „KI-Agenten erlauben“
ankreuzen. Dann den Agenten einmal verbinden:

```sh
claude mcp add --transport http konutra3d http://127.0.0.1:47163/mcp
```

**Für Apps, die ihre Werkzeuge selbst starten,** gibt es „Konfiguration für andere
Apps kopieren“. Sie sieht so aus, mit dem Pfad zu deinem AppImage:

```json
{ "mcpServers": { "konutra3d": { "command": "/pfad/zu/Konutra3D.AppImage", "args": ["--mcp"] } } }
```

Das Fenster öffnet sich dann von selbst, sobald der Agent zum ersten Mal ein Werkzeug
benutzt. Die Verbindung ist dabei schon eingeschaltet.

| Werkzeug | Zweck |
|---|---|
| `get_figure`, `list_options` | Figur und alle Einstellmöglichkeiten lesen |
| `change_figure`, `apply_preset`, `randomize`, `reset_figure` | Form, Look, Hautdetails, Make-up, Kleidung und einzelne Bewegungen des Gesichts |
| `set_face_shape` | Fertige Formen für einzelne Merkmale des Gesichts |
| `set_expression` | Fertige Gesichtsausdrücke |
| `undo`, `redo` | Schritte zurücknehmen und wiederholen |
| `set_view`, `take_picture` | Kamera, Bewegungen und Bilder für den Agenten |
| `list_figures`, `open_figure`, `save_figure`, `export_glb` | Bibliothek und Dateien |

Die Verbindung ist aus, bis du sie erlaubst, und endet mit dem Fenster. Sie ist nur
von diesem Computer aus erreichbar und nicht für Webseiten, hat aber kein Passwort:
Solange sie an ist, kann jedes Programm auf diesem Computer sie benutzen. Agenten
schreiben nur `.json`- und `.glb`-Dateien, für Godot auch die Importeinstellungen.
Dateien ersetzen oder ungespeicherte Änderungen verwerfen können sie nur mit einer
zusätzlichen Bestätigung im Aufruf; sie sind angewiesen, dich vorher zu fragen.

## Gesichtsformen

![Je acht Formen für Gesicht, Stirn, Nase, Lippen, Kinn und Ohren](docs/shapes.jpg)

Der Reiter „Gesicht“ bietet je acht fertige Formen für Gesicht, Stirn, Nase, Lippen,
Kinn und Ohren. Ein Klick auf ein Bild stellt nur die Regler dieses Merkmals ein, alle
Formen lassen sich also kombinieren. Die Regler darunter verfeinern sie. Wo ein Merkmal
sitzt, etwa die Höhe von Nase oder Ohren, bleibt gleich. Formen gelten immer für beide
Gesichtshälften.

„Geschlecht“ im Reiter „Körper“ ist eine Auswahl zwischen weiblich und männlich. Eine
neue Figur liegt dazwischen, bis du wählst. Dateien mit einer Mischung behalten sie.

## Haut und Augen

Der Reiter „Look“ bietet 8 Hauttöne und jede andere Farbe für Haut und Lippen, 51
Arten von Augen (natürlich, Tiere, Fantasie, Anime und Comic; eine davon in jeder
Farbe), 12 Arten von Augenbrauen, 3 von Wimpern und 4 von Zähnen. Ein neuer Hautton setzt auch
eine passende Lippenfarbe. Vorlagen behalten den Look, nur die Falten richten sich nach
dem Alter der Vorlage.

![Falten, Sommersprossen, Make-up auf heller und dunkler Haut, Bartstoppeln und geschlossene Augen](docs/details.jpg)

**Hautdetails:** Falten, Rötungen, Augenringe, Sommersprossen, Leberflecke und
Bartstoppeln. **Make-up:** Rouge, Lippenstift, Lidschatten, Lidstrich und Nagellack,
jeweils in jeder Farbe. Zu allem gibt es einen Regler für die Stärke. Die Details sind
auf die Textur gemalt und ändern die Oberfläche nicht, Falten werfen also keine
Schatten.

**Hautoberfläche:** Poren, ungleichmäßiger Glanz und kleine Farbunterschiede werden
einmal aus dem Körper in Ruhe berechnet. So sind keine Nähte zu sehen, und nichts
schwimmt, wenn sich die Figur bewegt. Stirn, Nase und Lippen glänzen mehr als der
Rest. Im Editor ist der Rand von Schatten weich und rötlich, auf dunkler Haut weniger.

![Helle und dunkle Haut ohne und mit Poren, Glanz und weichen Schatten](docs/skin.jpg)

*Links in jedem Paar 0.8.2, rechts 0.8.5.*

Exporte enthalten die Farben von Haut, Augen und Mund als eine Textur mit 2048 × 2048
Pixeln, die Poren als Normal-Map mit 4096 × 4096 und den Glanz als Roughness-Map mit
1024 × 1024. Den weichen Schattenrand und die
weichen Haarspitzen gibt es nur im Editor.
Augenbrauen, Wimpern und Zähne sind eigene Objekte.

**20 der Augen stehen unter CC BY.** Wer eine Figur damit veröffentlicht, muss ihren
Urheber nennen. Der Editor zeigt an, wen, und Exporte enthalten dieselbe Zeile im
Feld `copyright`. Die ganze Liste steht in `assets/licenses/MakeHuman-look.md`. Alle
anderen Augen sind CC0.

![Zwölf der Augen: natürlich, Tiere, Fantasie, Anime und Comic](docs/eyes.jpg)

*Augen in diesem Bild unter CC BY: „Graugrün“ von callharvey3d, „Schlange“ von
culturalibre, „Erde“, „Gold, funkelnd“ und „Glühend“ von Elvaerwyn, zugeschnitten und
skaliert; [Links](assets/licenses/MakeHuman-look.md).*

## Licht

Die Figur steht in einem Fotostudio: warmes Hauptlicht, kühles Aufhelllicht, ein
Kantenlicht von hinten und ein Raum mit leuchtenden Flächen, der von allen Seiten
Licht gibt und sich spiegelt. Der Raum wird beim Start berechnet, es gibt kein Bild
davon. AgX passt die Helligkeit an den Bildschirm an, damit dunkle Haut ihre Form und
helle Haut ihre Farbe behält. Exportierte Figuren enthalten kein Licht.

## Haare und Kleidung

![Sechs Figuren in Kleidern](docs/dresses.jpg)

![Hüte, Brillen und Bärte](docs/accessories.jpg)

*In diesem Bild unter CC BY: „Vollbart“, „Zylinder“ und „Schiebermütze“ von
Elvaerwyn, „Gezwirbelter Schnurrbart“ und „Melone“ von culturalibre, „Hut mit
Krempe“ und „Strickmütze“ von Mindfront sowie „Sonnenbrille“ von punkduck,
angepasst; [Links](assets/licenses/MakeHuman-clothes.md).*

Der Reiter „Kleidung“ bietet 15 Frisuren, 5 Bärte, 9 Hüte, 6 Brillen, 7 Kleider,
12 Oberteile, 10 Unterteile, 4 Arten Socken und 7 Paar Schuhe. Die
Listen sind in Damen, Herren und „Für alle“ unterteilt, aber jede Figur kann alles
tragen; nur zufällige Kleidung richtet sich nach dem Geschlecht. Alles lässt sich
kombinieren und beliebig einfärben. Nur ein Kleid und Ober- oder Unterteil ersetzen
einander. Ein Bart hat die Farbe der Haare, bis er eine eigene bekommt. Hüte
drücken die Haare darunter flach, und lange Ponys hängen vor der Brille. Hemden unter Jacken und der Rand der
Weihnachtsmütze bleiben weiß, Sonnenbrillen bleiben dunkel. Vorlagen ändern den
Körper und behalten die Kleidung.

**10 der Kleidungsstücke stehen unter CC BY**: zwei Bärte, sechs Hüte und zwei
Sonnenbrillen. Wie bei den Augen muss die Urheber nennen, wer eine Figur damit
veröffentlicht. Der Editor zeigt, wer zu nennen ist, und Exporte enthalten dieselben
Zeilen im Feld `copyright`.

Die Kleidung folgt jeder Körperform und Bewegung. Verdeckte Haut wird
weggelassen, und die Kleidung weicht aus, wo der Körper sonst durchstechen würde.
Es ist kein simulierter Stoff: Röcke und Kleider sind auf Gehen und Rennen
abgestimmt, aber bei anderen weiten Bewegungen kann am Saum noch ein Bein
durchscheinen, und Hände können weite Kleider berühren.

Beide Exporte enthalten die Kleidung als eigene Objekte am selben Skelett, jeweils
mit eigenem Material und einer grauen Textur, die mit der gewählten Farbe
multipliziert wird. „Kleidung“ und „Farben“ haben auf den Export keinen Einfluss.

## Mimik

![Ein neutrales Gesicht und elf Ausdrücke](docs/expressions.jpg)

Der Reiter „Mimik“ bietet 13 fertige Gesichtsausdrücke und einen Regler für ihre
Stärke. 16 Regler für Lider, Brauen, Mund und Nase verfeinern sie oder ergeben neue,
ohne „Symmetrisch“ auch für jede Seite einzeln. Bart, Augenbrauen und Wimpern gehen
mit. Der Ausdruck gehört zur Figur und wird mit ihr gespeichert.

Im Reiter „Bewegung“ blinzelt die Figur von selbst; „Blinzeln“ schaltet das ab.

Beide Exporte zeigen die Figur mit ihrem aktuellen Ausdruck. Zusätzlich enthalten sie
alle anderen als Formschlüssel (Shape Keys), in Godot Blend Shapes genannt. Bei 1
ersetzt jeder davon den aktuellen Ausdruck, bei 0 bewirkt er nichts:

- die 13 fertigen unter ihren englischen Namen, etwa `Happy` oder `Angry`
- `Neutral` und `Blink`
- einzelne Bewegungen, etwa `MouthOpen`, `MouthSmile`, `EyeClosedLeft` oder
  `BrowUpRight`

Wer im Spiel mehrere davon zusammenzählen will, exportiert am besten ein neutrales
Gesicht. Körper, Augenbrauen, Wimpern, Zähne und Bart sind eigene Objekte und müssen
gemeinsam eingestellt werden. Die Bewegungen enthalten kein Blinzeln, denn sonst
würden sie eigene Ausdrücke überschreiben. In Godot geht es so:

```gdscript
# Körper, Augenbrauen, Wimpern, Zähne und Bart ändern sich gemeinsam.
func express(strength: float, expression: String, figure: Node) -> void:
	for mesh: MeshInstance3D in figure.find_children("*", "MeshInstance3D"):
		var index := mesh.find_blend_shape_by_name(expression)
		if index >= 0:
			mesh.set_blend_shape_value(index, strength)


func blink(figure: Node) -> void:
	var tween := create_tween()
	tween.tween_method(express.bind("Blink", figure), 0.0, 1.0, 0.08)
	tween.tween_method(express.bind("Blink", figure), 1.0, 0.0, 0.16)
```

## Bewegungen

![Gehen, Rennen, Hocken, Sitzen und Winken](docs/motions.jpg)

Der Reiter „Bewegung“ spielt Stehen, Gehen, Rennen, Springen, Hocken, Sitzen und
Winken ab. Sieben Regler ändern den Stil, etwa Tempo, Schrittlänge oder Haltung. Sie
gehören zur Figur und werden mit ihr gespeichert.

Die Bewegungen sind berechnet, nicht aufgenommen. Schritte richten sich nach der
Beinlänge, und die Füße bleiben am Boden. Eigene Bewegungen aus Einzelbildern
lassen sich nicht anlegen.

Beide Exporte enthalten alle Bewegungen unter den Namen `Idle`, `Walk`, `Run`,
`Jump`, `Crouch`, `Sit` und `Wave`. Die Figur bewegt sich auf der Stelle. Bei Gehen und
Rennen zeigt der Editor das passende Tempo in m/s: So schnell im Spiel bewegt,
rutschen die Füße nicht. In Godot laufen alle außer `Jump` als Schleife.

## Aufbau

| Crate | Aufgabe |
|---|---|
| `character-core` | Reglerwerte, Vorlagen, Gesichtsformen, Zufall, Morphing, Skelett, Bewegungen, Zonen, Undo, Dateiformat und Sprachen, ohne Bevy |
| `glb-export` | schreibt eine Figur als GLB |
| `mcp-server` | Model Context Protocol für KI-Agenten, ohne Bezug zu Figuren |
| `editor-app` | Rendering, Kamera und Oberfläche |
| `asset-baker` | wandelt MakeHuman-Daten in `assets/*.bin` um |

## Dateiformat

Figuren liegen als versioniertes JSON vor. Jeder Regler steht mit einem Wert von
−1 bis 1 (manche der Mimik von 0 bis 1) unter festem Namen, paarige Regler mit `left` und `right` aus Sicht der
Figur. Hautdetails und Make-up stehen unter `details` mit einer Stärke von 0 bis 100.
Die Zahlen sind verlustfrei, eine geladene Figur entspricht also exakt der
gespeicherten. Dateien mit unbekannter Version lehnt der Editor ab.
Die Sprache der Oberfläche spielt für die Dateien keine Rolle.

## GLB-Export

![Eine exportierte Figur, in Blender gerendert](docs/blender.jpg)

*Eine exportierte Figur, in Blender gerendert*

Die Datei enthält die Figur in Ruhehaltung mit Normalen und UVs, in Metern, Y nach
oben, Blick nach +Z. Topologie, UVs und Knochen sind bei jeder Figur mit
gleicher Kleidung gleich. Gesichtsausdrücke sind als
[Formschlüssel](#mimik) enthalten. Die
Gelenke der 163 Knochen (auch Finger, Zehen und Gesicht) wandern mit den
Proportionen. Jeder Punkt hängt an höchstens vier Knochen. Körper, Augen
und Zunge haben eigene Materialien.

Bei jedem Knochen zeigt Y zum nächsten Gelenk, gebeugt wird um X.

## Godot

„Für Godot …“ schreibt eine GLB-Datei für Godot 4 und daneben eine
`.import`-Datei. Beide gehören zusammen ins Projekt, am einfachsten exportierst du
direkt dorthin.

- 56 Knochen mit den Namen aus Godots `SkeletonProfileHumanoid`, drei Materialien
  (Körper, Augen, Mund). Einzelne Zehen, Mimik- und Drehknochen entfallen,
  Kiefer und Augen bleiben beweglich.
- Beim Import bringt Godot die Figur in T-Haltung, das Skelett heißt
  `%GeneralSkeleton`. Animationen, die mit demselben Profil importiert wurden,
  passen damit auf jede Figur.
- Eine vorhandene `.import`-Datei bleibt beim erneuten Export unverändert.
- Quellen von Animationen brauchen Schulterknochen, wie es das Profil verlangt.
  Sonst stehen die Arme falsch.
- Ist bei der Animationsquelle „Fix Silhouette“ eingeschaltet, dort im Filter
  `LeftFoot` und `RightFoot` eintragen. Sonst zeigen die Zehen nach unten.

## Prüfen

```sh
cargo build
cargo test
cargo clippy --all-targets
```

Ist `blender` installiert, liest ein Test den Export dort ein, beugt ein Knie
und ändert den Gesichtsausdruck.
Ohne Blender wird er übersprungen. Unter Ubuntu braucht Blender dafür auch
`python3-numpy`. Ebenso prüft ein Test den Import in Godot, wenn `godot` im Pfad
liegt.

## Lizenz

Copyright © 2026 Darko-130

Konutra3D ist freie Software unter der [GNU General Public License](LICENSE),
Version 3 oder jeder späteren Version (`GPL-3.0-or-later`). Wer das Programm oder
etwas aus seinem Code Gebautes weitergibt, muss den Quellcode unter derselben
Lizenz anbieten. Es gibt keine Garantie.

Die Lizenz gilt für das Programm, nicht für deine Ergebnisse: Erstellte und
exportierte Charaktere darfst du frei verwenden, auch in kommerziellen Projekten.

**Bitte nenne Konutra3D**, wenn du etwas mit einem damit erstellten Charakter
veröffentlichst, etwa in den Credits deines Spiels oder der Beschreibung deines
Videos:

> Charakter erstellt mit Konutra3D (https://github.com/Darko-130/konutra3d)

Das ist eine Bitte, keine Bedingung der Lizenz. Exportierte Dateien enthalten die
Zeile auf Englisch in ihren Metadaten (`asset.extras.credit`).

## Assets

`assets/base_mesh.bin` (Basismesh `hm08`), `assets/targets.bin` (499
Morph-Targets) und `assets/skeleton.bin` (Skelett und Gewichte) stammen von
[MakeHuman](https://github.com/makehumancommunity/makehuman), Commit
`a8bc2d54ff0ac92e78ff71431b1023eda42bf482`, Dateien
`makehuman/data/3dobjs/base.obj`, `makehuman/data/targets/`,
`makehuman/data/rigs/default.mhskel` und `default_weights.mhw`. MakeHuman hat
seine Assets unter **CC0 1.0** freigegeben; der Text liegt in
`assets/licenses/MakeHuman-CC0-1.0.md`. Der Programmcode von MakeHuman steht
unter AGPL und wird hier nicht verwendet.

Übernommen werden Körper, Augen, Zähne und Zunge. Die Hilfsgeometrie dient
nur zum Anpassen der Kleidung; Kinder- und Genital-Targets entfallen. Welche Targets
benutzt werden, steht in `crates/character-core/src/morph.rs`. 

Haare, Kleidung, Schuhe und Zähne (`assets/wardrobe.bin`, `assets/garments/`) stammen aus
MakeHuman 1.1.1 und aus Paketen der MakeHuman-Community. In den Dateien von
MakeHuman 1.1.1 aus dem Jahr 2016 steht noch die AGPL; inzwischen hat MakeHuman
sie unter CC0 1.0 freigegeben. Urheber, Lizenzen und Einzelheiten stehen in
`assets/licenses/MakeHuman-clothes.md`.

Haut und Augen (`assets/look/`) stammen aus den Paketen `skins01`, `skins02` und
`system_eye_materials01` bis `03` der MakeHuman-Community. Urheber und Lizenzen
stehen in `assets/licenses/MakeHuman-look.md`.

Die Dateien lassen sich neu erzeugen:

```sh
git clone https://github.com/makehumancommunity/makehuman.git
git -C makehuman checkout a8bc2d54ff0ac92e78ff71431b1023eda42bf482
curl -O http://archive.ubuntu.com/ubuntu/pool/universe/m/makehuman/makehuman-data_1.1.1-1_all.deb
dpkg-deb -x makehuman-data_1.1.1-1_all.deb kleidung
# Vorher die Pakete bodyparts05, bodyparts06, dress01, glasses01, glasses02,
# hair01, hats01, hats03, pants01, shirts01, shoes01, skirts01 und underwear04 in
# je einen Ordner innerhalb von `packs` entpacken. Braucht numpy und Pillow.
python3 crates/asset-baker/garments.py kleidung/usr/share/makehuman/data \
    makehuman/makehuman/data/3dobjs/base.obj . assets/garments packs
cargo run --release -p asset-baker -- makehuman garments.json assets
# Vorher die vier Pakete in je einen Ordner entpacken.
python3 crates/asset-baker/look.py makehuman/makehuman/data/3dobjs/base.obj \
    assets/look skins01 eyes01 eyes02 eyes03
# Ebenso die Pakete skins01 und skins02. Muss nach look.py laufen.
python3 crates/asset-baker/skin_details.py makehuman/makehuman/data/3dobjs/base.obj \
    makehuman/makehuman/data/rigs/default.mhskel assets/look/details skins01 skins02
```
