# Connect Claude Code to Konutra3D

*[Deutsch](CLAUDE-CODE.de.md)* · [Back to the README](README.md)

Konutra3D has a built-in MCP server. Once connected, you describe a figure in Claude
Code, and Claude shapes it in the open editor. You see every step in the window and can
undo it with `Ctrl` + `Z`.

You need Konutra3D 0.9.1 and [Claude Code](https://code.claude.com/docs) on the same
computer.

There are two ways. Choose **one** of them.

## Way 1: you open the editor yourself

1. Start Konutra3D.
2. Click “AI agents” at the bottom and tick “Allow AI agents”.
3. Enter this in a terminal. Once is enough:

   ```sh
   claude mcp add --scope user --transport http konutra3d http://127.0.0.1:47163/mcp
   ```

4. Start `claude`.

The next time, only steps 1, 2 and 4 are needed. To save step 2, start the AppImage with
`--allow-agents`.

## Way 2: Claude opens the editor

Enter this once, with the full path to your AppImage:

```sh
claude mcp add --scope user konutra3d -- "$HOME/Downloads/Konutra3D-0.9.1-x86_64.AppImage" --mcp
```

The window opens by itself the first time Claude uses a tool, with the connection
switched on. If you move the file or download a new version, remove the connection (see
below) and add it again with the new path.

## Check the connection

```sh
claude mcp list
```

With way 1 and an open editor, it should say `konutra3d … Connected`. Inside Claude Code,
`/mcp` shows the same and lists the tools.

## Try it

Write to Claude Code, for example:

- “Make an athletic woman of about 30 in Konutra3D, with a snub nose, full lips and short
  dark hair.”
- “Look at the face from the side and make the chin a little stronger.”
- “Dress the figure for a wedding and show me a picture.”
- “Save the figure as Anna and export it for Godot to my project folder.”

Claude Code asks before it uses a tool. You decide whether to allow it once or always.

## Tools

| Tool | Purpose |
|---|---|
| `get_figure` | Read the current figure |
| `list_options` | Read everything that can be set |
| `change_figure` | Sliders, look, skin details, make-up and clothes |
| `apply_preset` | Start from a ready-made figure |
| `set_face_shape` | Ready-made shapes for face, forehead, nose, lips, chin and ears |
| `set_expression` | Ready-made expressions |
| `randomize` | Reroll the figure or a part of it |
| `reset_figure` | Start over |
| `undo`, `redo` | Take back and repeat steps |
| `set_view` | Camera, motions, clothes and colours in the window |
| `take_picture` | Picture of the figure for Claude |
| `list_figures`, `open_figure`, `save_figure` | Library and files |
| `export_glb` | Export for Blender, Godot and others |

## If it does not work

| Problem | Solution |
|---|---|
| `Failed to connect` or `ECONNREFUSED` | The editor is closed or “Allow AI agents” is not ticked. The tick has to be set again after every start |
| Claude does not know the tools | Enter `/mcp` in Claude Code and reconnect `konutra3d`, or restart Claude Code |
| “The editor did not answer” | The window is hidden or minimised. Bring it to the front |
| “Not possible” in the menu “AI agents” | Another Konutra3D window is probably open already. Close it |
| `konutra3d` already exists when adding | Remove the old connection first, see below |
| Claude Code runs in the cloud or on another computer | It cannot reach the editor. Use Claude Code on the computer Konutra3D runs on |

## Remove the connection

```sh
claude mcp remove --scope user konutra3d
```

## Safety

- The connection is off until you allow it. It ends when the window closes.
- It can only be reached from this computer, not from the internet or by web pages.
- There is no password: while it is on, every program on this computer can use it.
- Claude has to confirm separately before it replaces files or gives up unsaved changes,
  and is told to ask you first.
