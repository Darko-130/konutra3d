# Konutra3D

*[Deutsch](README.de.md)*

A desktop app for Linux (Wayland and X11) for shaping 3D human characters. It
offers sliders for body and face, direct shaping with the mouse, skin, make-up and eyes, hair and
clothes, facial expressions, presets, random figures, motions, undo, a library with pictures of all figures, and GLB export with a skeleton. The
user interface is available in English and German.

Status: **milestone 15**.

![Eight very different figures side by side](docs/figures.jpg)

![Close-ups of their faces](docs/faces.jpg)

| | |
|---|---|
| ![Body tab with sliders](docs/body.png) | ![Face tab with a close-up of the head](docs/face.png) |
| ![Look tab with skin tones and eyes](docs/look.png) | ![Clothes tab with a dressed figure](docs/clothes.png) |
| ![Expression tab with a laughing figure](docs/expression.png) | ![Motion tab with a running figure](docs/motion.png) |
| ![Menu that lets AI agents in](docs/agents.png) | ![Library with a picture of every figure](docs/library.png) |

## AppImage

The AppImage runs without installation on distributions with glibc 2.31 or later,
such as Zorin OS 16 and Ubuntu 20.04. It needs a GPU with a Vulkan driver.

| File | For |
|---|---|
| `Konutra3D-…-x86_64.AppImage` | PCs and laptops with an Intel or AMD processor |
| `Konutra3D-…-aarch64.AppImage` | 64-bit ARM processors |

```sh
chmod +x Konutra3D-*.AppImage
./Konutra3D-*-$(uname -m).AppImage
```

If a message about `libfuse` or `fusermount` appears, start it with
`--appimage-extract-and-run`. If no Vulkan driver is found, install
`libvulkan1 mesa-vulkan-drivers`.

To build it yourself:

```sh
rustup target add x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu
pip install cargo-zigbuild ziglang
packaging/build-appimage.sh x86_64
packaging/build-appimage.sh aarch64
```

## Requirements

- Rust 1.97.1 or later (<https://rustup.rs>)
- A GPU with a Vulkan driver
- System packages on Ubuntu/Debian:

  ```sh
  sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
      libxkbcommon-x11-0 libx11-6 libxcursor1 libxi6 libxrandr2 \
      libvulkan1 mesa-vulkan-drivers
  ```

  `mesa-vulkan-drivers` is for AMD and Intel. For NVIDIA, Vulkan comes with the
  vendor's driver.

File dialogs use the desktop portal (`xdg-desktop-portal`, included with GNOME and
KDE) or fall back to `zenity`.

## Running

```sh
git clone https://github.com/Darko-130/konutra3d.git
cd konutra3d
cargo run
```

On Wayland, `WAYLAND_DISPLAY= cargo run` forces X11 (XWayland).

## Controls

All shortcuts at a glance: [SHORTCUTS.md](SHORTCUTS.md)

| Input | Effect |
|---|---|
| Left-drag on the body | Shape the highlighted zone; a hint names the sliders. Not in “Expression” and “Motion” |
| Left-drag beside it, or right-drag | Rotate |
| Middle-drag or Shift + drag | Pan |
| Mouse wheel | Zoom |
| `1`–`7` | Full body, face, upper body, legs, side, back, face profile |
| “Body” / “Face” / “Look” / “Clothes” / “Expression” / “Motion” | Switch between the tabs; the camera follows |
| “Presets” | Use one of nine ready-made figures |
| “Random” | Randomise the whole figure, only the body, only the face, only the expression, only skin and eyes or only the clothes |
| A picture in the “Face” tab | Give this feature of the face a ready-made shape |
| Drag a slider | Change the shape; numbers can also be typed in |
| Double-click a slider name | Reset the slider |
| `Space` in the “Motion” tab | Pause and resume |
| “Colours” off | Grey clay look without eyebrows and eyelashes, only in the editor |
| “Clothes” off | Hide hair and clothes in the editor while shaping the body |
| “Symmetric” off | Shape arms, legs, eyes, cheeks and ears per side |
| `Ctrl+Z`, `Ctrl+Shift+Z` or `Ctrl+Y` | Undo, redo |
| `Ctrl+L` | Show or hide the library |
| `Ctrl+N`, `Ctrl+S`, `Ctrl+Shift+S` | New, save, save as |
| `Ctrl+O` | Open a file from any folder |
| `Ctrl+E` | Export as GLB |
| `Ctrl+G` | Export for Godot |
| “Reset section” | Reset all sliders of a section |
| “AI agents” at the bottom | Let AI agents use the editor |
| “English” / “Deutsch” at the bottom | Switch the language |

“New”, opening a figure and closing the window ask first if there are unsaved changes.
Presets and random figures can be undone.

The app starts in English and remembers the chosen language in
`~/.config/konutra3d/language` (or below `$XDG_CONFIG_HOME`).

## Library

“Library” shows all your figures with a picture, either the full body or the face.
A click opens a figure. “…” or a right click offers more: duplicate, rename, or move
to the trash, from which your desktop can restore it. You can search by name and sort.

“Save” asks for a name the first time and puts the figure into the folder `Konutra3D`
among your documents. Figures you open from or save to other folders appear in the
library too, and “Add figures …” brings in several at once. Those files stay where
they are; “Remove from the library” only takes them off the list.

The list of added figures is in `~/.config/konutra3d/library.json`. The pictures are
in `~/.cache/konutra3d/pictures` and can be deleted at any time; the editor takes them
again when needed.

## AI agents

Step by step, with help if something goes wrong: [CLAUDE-CODE.md](CLAUDE-CODE.md)

AI agents such as Claude Code can use the open editor through the
[Model Context Protocol](https://modelcontextprotocol.io) (MCP). You describe a
figure, the agent moves the sliders, looks at pictures of the result and corrects it.
You see every step in the window and can undo it.

**With the editor open:** click “AI agents” at the bottom and tick “Allow AI agents”.
Then connect the agent once:

```sh
claude mcp add --transport http konutra3d http://127.0.0.1:47163/mcp
```

**For apps that start their tools themselves,** use “Copy configuration for other
apps”. It looks like this, with the path to your AppImage:

```json
{ "mcpServers": { "konutra3d": { "command": "/path/to/Konutra3D.AppImage", "args": ["--mcp"] } } }
```

The window then opens by itself the first time the agent uses a tool, with the
connection switched on.

| Tool | Purpose |
|---|---|
| `get_figure`, `list_options` | Read the figure and everything that can be set |
| `change_figure`, `apply_preset`, `randomize`, `reset_figure` | Shape, look, skin details, make-up, clothes and single movements of the face |
| `set_face_shape` | Ready-made shapes for single features of the face |
| `set_expression` | Ready-made expressions |
| `undo`, `redo` | Take back and repeat steps |
| `set_view`, `take_picture` | Camera, motions, and pictures for the agent |
| `list_figures`, `open_figure`, `save_figure`, `export_glb` | Library and files |

The connection is off until you allow it and ends with the window. It can only be
reached from this computer and not by web pages, but there is no password: while it is
on, every program on this computer can use it. Agents only write `.json` and `.glb`
files, for Godot also the import settings. They replace files or give up unsaved
changes only with an extra confirmation in the call, which they are told to ask you
for first.

## Shapes of the face

![Eight shapes each for face, forehead, nose, lips, chin and ears](docs/shapes.jpg)

The “Face” tab offers eight ready-made shapes each for the face, forehead, nose, lips,
chin and ears. A click on a picture sets only the sliders of this feature, so all shapes
can be combined. The sliders below refine them. Where a feature sits, such as the height
of nose or ears, stays as it is. Shapes always apply to both sides of the face.

“Gender” in the “Body” tab is a choice between female and male. A new figure is in
between until you choose. Files that hold a mixture keep it.

## Skin and eyes

The “Look” tab offers 8 skin tones and any other colour for skin and lips, 51 kinds
of eyes (natural, animal, fantasy, anime and toon; one of them in any colour), 12
kinds of eyebrows, 3 of eyelashes and 4 of teeth. A new skin tone also sets a matching colour
for the lips. Presets keep the look, only the wrinkles follow the age of the preset.

![Wrinkles, freckles, make-up on light and dark skin, stubble and closed eyes](docs/details.jpg)

**Skin details:** wrinkles, redness, dark circles, freckles, moles and stubble.
**Make-up:** blusher, lipstick, eyeshadow, eyeliner and nail polish, each in any
colour. Every one of them has a slider for its strength. They are painted on the
texture and do not change the surface, so wrinkles cast no shadows.

**Surface of the skin:** pores, uneven shine and small differences in colour are
computed once from the body at rest, so no seams show and nothing swims when the
figure moves. Forehead, nose and lips shine more than the rest. In the editor the
edge of a shadow is soft and reddish, less so on dark skin.

![Light and dark skin without and with pores, shine and soft shadows](docs/skin.jpg)

*On the left of each pair 0.8.2, on the right 0.8.5.*

Exports contain the colours of skin, eyes and mouth as one texture of 2048 × 2048
pixels, the pores as a normal map of 4096 × 4096 and the shine as a roughness map of
1024 × 1024. The soft edge of shadows and the soft
tips of the hair exist only in the editor.
Eyebrows, eyelashes and teeth are separate objects.

**20 of the eyes are licensed under CC BY.** Whoever publishes a figure with them has
to name their author. The editor shows whom to name, and exports hold the same line
in the field `copyright`. The full list is in `assets/licenses/MakeHuman-look.md`.
All other eyes are CC0.

![Twelve of the eyes: natural, animal, fantasy, anime and toon](docs/eyes.jpg)

*Eyes in this picture under CC BY: “Grey-green” by callharvey3d, “Snake” by
culturalibre, “Earth”, “Gold, sparkling” and “Glowing” by Elvaerwyn, cropped and
resized; [links](assets/licenses/MakeHuman-look.md).*

## Light

The figure stands in a photo studio: a warm key light, a cool fill light, a rim light
from behind, and a room with glowing panels that lights and reflects from all sides.
The room is computed when the program starts, there is no picture of it. Brightness is
reduced to the screen with AgX, so that dark skin keeps its shape and light skin its
colour. Exported figures bring no light with them.

## Hair and clothes

![Six figures in dresses](docs/dresses.jpg)

![Hats, glasses and beards](docs/accessories.jpg)

*In this picture under CC BY: “Full beard”, “Top hat” and “Flat cap” by Elvaerwyn,
“Curled moustache” and “Bowler hat” by culturalibre, “Brimmed hat” and “Knitted hat”
by Mindfront and “Sunglasses” by punkduck, adapted;
[links](assets/licenses/MakeHuman-clothes.md).*

The “Clothes” tab offers 15 hairstyles, 5 beards, 9 hats, 6 pairs of glasses, 7
dresses, 12 tops, 10 bottoms, 4 kinds of socks and 7 pairs of shoes. The lists are
sorted into women, men and everyone, but every figure can wear everything; only random
clothes follow the gender. All of them can be combined and take on any colour. Only a
dress and top or bottom replace each other. A beard keeps the colour of the hair until it gets its own. Hats flatten the
hair below them, and bangs hang in front of glasses. Shirts below jackets and the trim of the Santa hat stay white, and
sunglasses stay dark. Presets change the body and keep the clothes.

**10 of the garments are licensed under CC BY**: two beards, six hats and two pairs of
sunglasses. As with the eyes, whoever publishes a figure with them has to name their
author. The editor shows whom to name, and exports hold the same lines in the field
`copyright`.

Garments follow every body shape and motion. Skin that is out of sight below them
is left out, and garments give way where the body would poke through. They are not
simulated cloth: skirts and dresses are fitted to walking and running, but in other
wide movements a leg can still show through at the hem, and hands can touch wide
dresses.

Both exports contain what the figure wears as separate objects on the same
skeleton, each with its own material and a grey texture that is multiplied by the
chosen colour. “Clothes” and “Colours” do not affect the export.

## Expressions

![A neutral face and eleven expressions](docs/expressions.jpg)

The “Expression” tab offers 13 ready-made expressions and a slider for their
strength. 16 sliders for eyelids, eyebrows, mouth and nose refine them or make new
ones, also per side if “Symmetric” is off. Beards, eyebrows and eyelashes follow.
The expression belongs to the figure and is saved with it.

In the “Motion” tab the figure blinks by itself; “Blink” switches this off.

Both exports show the figure with its current expression. They also contain all others
as shape keys, which Godot calls blend shapes. At 1 each of them replaces the
current expression; at 0 it does nothing:

- the 13 ready-made ones under their English names, such as `Happy` or `Angry`
- `Neutral` and `Blink`
- single movements, such as `MouthOpen`, `MouthSmile`, `EyeClosedLeft` or
  `BrowUpRight`

Export a neutral face if you want to add several of them up in a game. Body,
eyebrows, eyelashes, teeth and beard are separate objects and have to be set
together. The motions do not contain blinking, because they would then override
your own expressions. In Godot it works like this:

```gdscript
# Body, eyebrows, eyelashes, teeth and beard change together.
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

## Motions

![Walking, running, crouching, sitting and waving](docs/motions.jpg)

The “Motion” tab plays standing, walking, running, jumping, crouching, sitting and
waving. Seven sliders change the style, such as pace, step length or posture. They
belong to the figure and are saved with it.

The motions are computed, not recorded. Steps depend on the leg length, and the
feet stay on the floor. Creating your own keyframe animations is not supported.

Both exports contain all motions, named `Idle`, `Walk`, `Run`, `Jump`, `Crouch`,
`Sit` and `Wave`. The figure moves on the spot. For walking and running the editor
shows the matching speed in m/s: moved at this speed in a game, the feet do not
slide. In Godot all of them loop except `Jump`.

## Structure

| Crate | Purpose |
|---|---|
| `character-core` | Slider values, presets, shapes of the face, random figures, morphing, skin and eyes, clothes, skeleton, motions, zones, undo, file format and languages, without Bevy |
| `glb-export` | Writes a figure as GLB |
| `mcp-server` | Model Context Protocol for AI agents, knows nothing about figures |
| `editor-app` | Rendering, camera and user interface |
| `asset-baker` | Converts MakeHuman data into `assets/*.bin` |

Interface texts are written in both languages side by side, as in
`lang.pick("Save", "Speichern")`.

## File format

Figures are stored as versioned JSON. Every slider has a fixed name and a value
from −1 to 1, some expressions from 0 to 1; paired sliders have `left` and `right` from the figure's point of
view. Colours and eyes are stored in `look`, skin details and make-up in `details` with a strength from 0 to 100, clothes, eyebrows, eyelashes and teeth in `outfit` with a
name and colour for each slot. Numbers are stored without loss, so a loaded figure is exactly the saved one.
The editor rejects files with an unknown version. Files do not depend on the
language of the interface.

## GLB export

![An exported figure rendered in Blender](docs/blender.jpg)

*An exported figure, rendered in Blender*

The file contains the figure in its rest pose with normals and UVs, in metres, Y up,
facing +Z. Topology, UVs and bones are the same for every figure that
wears the same clothes. Expressions are included as
[shape keys](#expressions). The joints of the
163 bones (including fingers, toes and face) move with the proportions. Each vertex
is attached to at most four bones. Body, eyes and tongue have separate
materials.

For every bone, Y points to the next joint, and it bends around X.

## Godot

“For Godot …” writes a GLB file for Godot 4 and an `.import` file next to it. Both
belong in the project together, so it is easiest to export straight into it.

- 56 bones with the names from Godot's `SkeletonProfileHumanoid`, three materials
  (body, eyes, mouth). Single toes, facial bones and twist bones are left out; jaw
  and eyes remain movable.
- On import Godot puts the figure into a T-pose and names the skeleton
  `%GeneralSkeleton`. Animations imported with the same profile then fit every
  figure.
- An existing `.import` file is left unchanged when you export again.
- Animation sources need shoulder bones, as the profile requires. Otherwise the
  arms end up in the wrong position.
- If “Fix Silhouette” is enabled for the animation source, add `LeftFoot` and
  `RightFoot` to its filter. Otherwise the toes point downwards.

## Checks

```sh
cargo build
cargo test
cargo clippy --all-targets
```

If `blender` is installed, one test imports the export there, bends a knee and changes the expression.
Without Blender it is skipped. On Ubuntu, Blender also needs `python3-numpy` for
this. Another test checks the import in Godot if `godot` is in the path.

## Licence

Copyright © 2026 Darko-130

Konutra3D is free software under the [GNU General Public License](LICENSE),
version 3 or any later version (`GPL-3.0-or-later`). Anyone who passes on the
program or something built from its code must offer the source code under the same
licence. There is no warranty.

The licence covers the program, not what you make with it: characters you create
and export may be used freely, including in commercial projects.

**Please credit Konutra3D** when you publish something with a character made with
it, for example in the credits of your game or in the description of your video:

> Character created with Konutra3D (https://github.com/Darko-130/konutra3d)

This is a request, not a condition of the licence. Exported files carry the same
line in their metadata (`asset.extras.credit`).

## Assets

`assets/base_mesh.bin` (base mesh `hm08`), `assets/targets.bin` (499 morph targets)
and `assets/skeleton.bin` (skeleton and weights) come from
[MakeHuman](https://github.com/makehumancommunity/makehuman), commit
`a8bc2d54ff0ac92e78ff71431b1023eda42bf482`, files
`makehuman/data/3dobjs/base.obj`, `makehuman/data/targets/`,
`makehuman/data/rigs/default.mhskel` and `default_weights.mhw`. MakeHuman has
released its assets under **CC0 1.0**; the text is in
`assets/licenses/MakeHuman-CC0-1.0.md`. MakeHuman's program code is licensed under
the AGPL and is not used here.

Body, eyes, teeth and tongue are included. The helper geometry for clothes and hair
is only used to fit garments; child and genital targets are left out. The targets in use are listed in
`crates/character-core/src/morph.rs`. 

Hair, clothes, shoes and teeth (`assets/wardrobe.bin`, `assets/garments/`) come from
MakeHuman 1.1.1 and from asset packs of the MakeHuman community. The files of
MakeHuman 1.1.1 from 2016 still name the AGPL; MakeHuman has since released them
under CC0 1.0. Authors, licences and details are in
`assets/licenses/MakeHuman-clothes.md`.

Skin and eyes (`assets/look/`) come from the asset packs `skins01`, `skins02` and
`system_eye_materials01` to `03` of the MakeHuman community. Authors and licences
are in `assets/licenses/MakeHuman-look.md`.

To regenerate the files:

```sh
git clone https://github.com/makehumancommunity/makehuman.git
git -C makehuman checkout a8bc2d54ff0ac92e78ff71431b1023eda42bf482
curl -O http://archive.ubuntu.com/ubuntu/pool/universe/m/makehuman/makehuman-data_1.1.1-1_all.deb
dpkg-deb -x makehuman-data_1.1.1-1_all.deb clothes
# Unpack the asset packs bodyparts05, bodyparts06, dress01, glasses01, glasses02,
# hair01, hats01, hats03, pants01, shirts01, shoes01, skirts01 and underwear04 into
# one folder each inside of `packs` first. Needs numpy and Pillow.
python3 crates/asset-baker/garments.py clothes/usr/share/makehuman/data \
    makehuman/makehuman/data/3dobjs/base.obj . assets/garments packs
cargo run --release -p asset-baker -- makehuman garments.json assets
# Unpack the four asset packs into one folder each first.
python3 crates/asset-baker/look.py makehuman/makehuman/data/3dobjs/base.obj \
    assets/look skins01 eyes01 eyes02 eyes03
# The same for the packs skins01 and skins02. Has to run after look.py.
python3 crates/asset-baker/skin_details.py makehuman/makehuman/data/3dobjs/base.obj \
    makehuman/makehuman/data/rigs/default.mhskel assets/look/details skins01 skins02
```
