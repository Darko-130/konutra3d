# Konutra3D

*[English](README.md)*

Desktop-App für Linux (Wayland und X11), mit der sich menschliche 3D-Charaktere
formen lassen. Stand: **Meilenstein 7** –
Regler für Körper und Gesicht, direktes Formen mit der Maus, Vorlagen,
Zufallsfiguren, Bewegungen, Undo, Speichern, Laden und GLB-Export mit Skelett.
Die Oberfläche gibt es auf Englisch und Deutsch.

![Reiter „Gesicht“ mit Reglern und Nahansicht des Kopfes](docs/face.png)

![Reiter „Bewegung“ mit rennender Figur](docs/motion.png)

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
| Am Körper links ziehen | Die eingefärbte Zone formen; ein Hinweis nennt die Regler |
| Daneben links ziehen oder rechts ziehen | Drehen |
| Mitte ziehen oder Umschalt + ziehen | Verschieben |
| Mausrad | Zoomen |
| `1`–`7` | Ganzer Körper, Gesicht, Oberkörper, Beine, Seite, Rücken, Gesichtsprofil |
| „Körper“ / „Gesicht“ / „Bewegung“ | Reglergruppe wechseln, die Kamera fährt mit |
| „Vorlagen“ | Eine von neun fertigen Figuren übernehmen |
| „Zufall“ | Ganze Figur, nur Körper oder nur Gesicht würfeln |
| Regler ziehen | Form ändern; Zahlen lassen sich auch eintippen |
| Doppelklick auf einen Reglernamen | Regler zurücksetzen |
| `Leertaste` im Reiter „Bewegung“ | Anhalten und weiterspielen |
| „Symmetrisch“ aus | Arme, Beine, Augen, Wangen und Ohren je Seite formen |
| `Strg+Z`, `Strg+Umschalt+Z` oder `Strg+Y` | Rückgängig, Wiederholen |
| `Strg+N`, `Strg+O`, `Strg+S`, `Strg+Umschalt+S` | Neu, Öffnen, Speichern, Speichern als |
| `Strg+E` | Als GLB exportieren |
| `Strg+G` | Für Godot exportieren |
| „Bereich zurücksetzen“ | Alle Regler eines Bereichs zurücksetzen |
| „English“ / „Deutsch“ ganz unten | Sprache wechseln |

Bei „Neu“, „Öffnen“ und beim Schließen fragt der Editor nach, wenn Änderungen noch
nicht gespeichert sind. Vorlagen und Zufall lassen sich rückgängig machen.

Die App startet auf Englisch und merkt sich die gewählte Sprache in
`~/.config/konutra3d/language` (oder unter `$XDG_CONFIG_HOME`).

## Bewegungen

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
| `character-core` | Reglerwerte, Vorlagen, Zufall, Morphing, Skelett, Bewegungen, Zonen, Undo, Dateiformat und Sprachen, ohne Bevy |
| `glb-export` | schreibt eine Figur als GLB |
| `editor-app` | Rendering, Kamera und Oberfläche |
| `asset-baker` | wandelt MakeHuman-Daten in `assets/*.bin` um |

## Dateiformat

Figuren liegen als versioniertes JSON vor. Jeder Regler steht mit einem Wert von
−1 bis 1 unter festem Namen, paarige Regler mit `left` und `right` aus Sicht der
Figur. Die Zahlen sind verlustfrei, eine geladene Figur entspricht also exakt der
gespeicherten. Dateien mit unbekannter Version lehnt der Editor ab.
Die Sprache der Oberfläche spielt für die Dateien keine Rolle.

## GLB-Export

Die Datei enthält die Figur in Ruhehaltung mit Normalen und UVs, in Metern, Y nach
oben, Blick nach +Z. Topologie, UVs und Knochen sind bei jeder Figur gleich. Die
Gelenke der 163 Knochen (auch Finger, Zehen und Gesicht) wandern mit den
Proportionen. Jeder Punkt hängt an höchstens vier Knochen. Körper, Augen, Zähne
und Zunge haben eigene graue Materialien.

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

Ist `blender` installiert, liest ein Test den Export dort ein und beugt ein Knie.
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

`assets/base_mesh.bin` (Basismesh `hm08`), `assets/targets.bin` (470
Morph-Targets) und `assets/skeleton.bin` (Skelett und Gewichte) stammen von
[MakeHuman](https://github.com/makehumancommunity/makehuman), Commit
`a8bc2d54ff0ac92e78ff71431b1023eda42bf482`, Dateien
`makehuman/data/3dobjs/base.obj`, `makehuman/data/targets/`,
`makehuman/data/rigs/default.mhskel` und `default_weights.mhw`. MakeHuman hat
seine Assets unter **CC0 1.0** freigegeben; der Text liegt in
`assets/licenses/MakeHuman-CC0-1.0.md`. Der Programmcode von MakeHuman steht
unter AGPL und wird hier nicht verwendet.

Übernommen werden Körper, Augen, Zähne und Zunge. Die Hilfsgeometrie für
Kleidung und Haare sowie Kinder- und Genital-Targets entfallen. Welche Targets
benutzt werden, steht in `crates/character-core/src/morph.rs`. Die Dateien
lassen sich neu erzeugen:

```sh
git clone https://github.com/makehumancommunity/makehuman.git
git -C makehuman checkout a8bc2d54ff0ac92e78ff71431b1023eda42bf482
cargo run -p asset-baker -- makehuman assets
```
