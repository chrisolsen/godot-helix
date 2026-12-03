<p align="center">
  <img src="media/icon.png" alt="GodotHelix Logo" width="128" height="128" />
</p>

<h1 align="center">GodotHelix</h1>

<p align="center">
  <b>Helix emulation for Godot's built-in script editor.</b>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Godot-4.5%2B-478cbf?logo=godot-engine&logoColor=white" alt="Requires Godot 4.5 or newer">
  <a href="https://store.godotengine.org/asset/chrisolsen/godothelix/">
    <img src="https://img.shields.io/badge/Godot%20Asset%20Store-GodotHelix-478cbf?logo=godot-engine&logoColor=white" alt="Godot Asset Store listing">
  </a>
  <a href="https://github.com/hmdfrds/godot-helix/actions/workflows/ci.yml">
    <img src="https://github.com/hmdfrds/godot-helix/actions/workflows/ci.yml/badge.svg" alt="CI">
  </a>
  <img src="https://img.shields.io/github/license/hmdfrds/godot-helix" alt="License">
</p>

<p align="center">
  <img src="media/hero.gif" alt="GodotHelix Demo" width="800" />
</p>

---
GodotHelix brings [Helix](https://helix-editor.com)-style modal editing to
Godot's script editor: select first, then act. It runs inside Godot's own
`CodeEdit`, so Godot's auto-indent, auto-closing brackets, code completion,
breakpoints and folding keep working.

## Requirements

Godot 4.5 or newer, and Godot's own script editor. The plugin has no effect in
Rider, VS Code or any other external editor. Prebuilt binaries cover Linux and
Windows x86_64, macOS universal, and Godot's Android editor on arm64 and x86_64
([experimental](#the-android-editor-experimental)); Linux arm64, and any Linux
with glibc older than 2.34 (Ubuntu 20.04, Debian 11, RHEL 8), need a
[source build](docs/BUILDING.md). On 4.5, `d` and `r` in the FileSystem dock
do nothing, because they use an API Godot added in 4.6.

## Installation

The addon folder is `addons/godot_helix/` and the plugin is listed as
**GodotHelix**. Its settings live under **Editor Settings > Plugins >
GodotVim**, the name they had before GodotHelix, so existing settings carry
over. Coming from GodotVim, remove the old copy first: see
[docs/UPGRADING.md](docs/UPGRADING.md).

### From the Godot asset library

1. In your project, open the asset library tab and search for **GodotHelix**.
   The listing is at
   [store.godotengine.org/asset/chrisolsen/godothelix](https://store.godotengine.org/asset/chrisolsen/godothelix/).
2. **Download**, then **Install** with **Ignore asset root** left checked.
   Unchecking it puts the files in the wrong place.
3. **Project > Project Settings > Plugins**, enable **GodotHelix**.
4. Restart the editor.

### From a release zip

1. Download the release zip (`godot-helix-vX.Y.Z.zip`) from the
   [releases page](https://github.com/hmdfrds/godot-helix/releases/latest).
2. Extract it. The folder inside contains `addons/` and nothing else.
   `LICENSE`, `README.md`, `docs/` and `.godot-helix.toml.example` all live
   inside `addons/godot_helix/`, so installing the addon cannot overwrite
   anything in your project root.
3. Copy `addons/godot_helix/` into your project, giving
   `<your-project>/addons/godot_helix/`.
4. **Project > Project Settings > Plugins**, enable **GodotHelix**.
5. Restart the editor.

## Quick start

Open any script. The caret turns into a block and a mode indicator (`NOR`)
appears at the bottom right of the editor. That indicator is how you know the
plugin is running.

| Keys | What happens |
|------|--------------|
| `i` / `a` | Insert before / after the selection (`INS`) |
| `Esc` | Back to Normal mode (`NOR`) |
| `w`, `b`, `e` | Select to the next word start, previous word start, next word end |
| `x` | Select the line; press again to add the next line |
| `d` | Delete the selection |
| `c` | Change the selection: delete it and enter Insert mode |
| `v` | Select mode (`SEL`): motions extend the selection |
| `/pattern` | Search forward; `n` and `N` select the next and previous match |
| `%` then `s` | Select every match of a regex in the whole file, one cursor each |
| `u` / `U` | Undo / redo |
| `:w` | Save the script |
| `:run` | Run the project (F5) |
| `space f` | Godot's Quick Open |
| `Ctrl+h/j/k/l` | Move focus between Godot's panels |

The keymap is Helix's default keymap:
[docs.helix-editor.com/keymap.html](https://docs.helix-editor.com/keymap.html).
[docs/REFERENCE.md](docs/REFERENCE.md) lists every key as GodotHelix runs it.
Nothing needs configuring; the plugin works with no config file at all.

## Differences from Helix

GodotHelix is Helix's keymap and selection model on top of Godot's editor, not
Helix itself. What differs:

- **Insert mode is Godot's.** Godot types your text, so auto-indent,
  auto-closing brackets and completion work as in vanilla Godot. Only the keys
  Helix binds in Insert mode reach GodotHelix: `Esc`, `C-s`, `C-x`, `C-r`,
  `C-w`, `A-backspace`, `A-d`, `A-del`, `C-u`, `C-k`, `C-h`, `C-d` and `C-j`.
  On the completion popup, `C-n` and `C-p` move, `C-y` accepts and `C-e`
  closes it; Enter, Tab and the arrows do what Godot does.
- **No syntax tree, no language server.** Tree-sitter commands (`A-p`, `A-n`,
  `A-a`, `A-I`, `A-e`, `A-b`, `]f`, `]t`, `]a`, `]c`, `]T` and their `[`
  forms), jump labels (`gw`), change navigation (`]g`, `[g`), the jumplist,
  changed-file, workspace-symbol and diagnostics pickers, rename, code actions,
  references (`gr`, `space h`), `gf`, `gm` and diagnostic navigation show an
  error in the status bar. `A-o` and `A-i` expand and shrink the selection by
  bracket and quote pairs instead.
- **Godot fills in where it can.** `space f` and `space F` open Quick Open,
  `space b` Quick Open Script, `space s` Go to Function, `space /` Find in
  Files, `space ?` the Command Palette, `space k` the documentation tooltip.
  `gd`, `gy` and `gi` use Godot's go to definition, `=` runs Godot's Auto
  Indent, `ga` goes back in the script history, `gn` and `gp` switch script
  tabs.
- **Windows are Godot's panels.** There are no splits. `C-w h/j/k/l` (and
  `space w h/j/k/l`) move focus between Godot's panels, `C-w w` cycles them,
  `C-w q` closes the script tab.
- **Undo.** `u` and `U` are GodotHelix's own history, one step per insert.
  Ctrl+Z and Ctrl+Y are not bound, so they still run Godot's undo and redo.
- **`.` repeats the last insert** by replaying its keys. Text Godot inserted
  from the completion popup is not replayed as the completed text.
- **The clipboard.** `space y`, `space p` and the rest, and the `"+` and `"*`
  registers, are the system clipboard; plain `y` and `p` are not.
- **Key chords Helix does not bind go to Godot**, so F5, Ctrl+Z and your own
  editor shortcuts work in Normal mode. Note that Helix binds `C-s` (save
  selection), `C-c` (toggle comments), `C-a` and `C-x` (increment, decrement)
  and `C-f`, `C-b`, `C-u`, `C-d`, `C-i`, `C-o` itself; remap them in
  `config.toml` if you want Godot's meaning back.
- **The mouse.** A click or drag sets the selection; a drag in Normal mode is
  a selection, as in Helix. Alt+click carets become extra selections.

## Godot commands

| Command | What it does |
|---------|--------------|
| `:w`, `:wq`, `:q`, `:q!`, `:wa` | Save, save and close, close the script tab, discard, save all |
| `:o {path}`, `:bn`, `:bp`, `:bc` | Open a file, next and previous script tab, close the tab |
| `:run`, `:runcurrent`, `:stop` | Run the main scene, run the current scene, stop |
| `:GodotBreakpoint`, `:next`, `:stepin`, `:cont`, `:pause` | Debugger |
| `:Scene`, `:FileSystem`, `:Inspector`, `:Output`, `:Script` | Focus a dock or the Script editor |
| `:zen`, `:unzen` | Distraction-free mode |
| `:sort`, `:rsort`, `:N`, `:sh {cmd}` | Sort, go to line `N`, run a shell command |
| `:config-new`, `:config-open`, `:config-reload` | Write, open and reload your config |

Outside the script editor, the docks have keys of their own: `j`/`k`/`h`/`l`
navigate a focused dock, `/` jumps to its filter box and `Esc` returns to the
script; in the FileSystem dock `a` creates, `d` deletes, `r` renames, `y`
copies the path and `R` rescans; in the Debugger `J` and `K` walk stack frames,
`G` jumps to the deepest and `y` copies the row. All of them are rebindable.

[All `:` commands](docs/REFERENCE.md#-commands) ·
[Godot commands](docs/REFERENCE.md#godot-commands) ·
[Panel key bindings](docs/REFERENCE.md#panel-key-bindings)

<p align="center">
  <img src="media/dock_filesystem.gif" alt="Panel navigation" width="800" />
  <br><em>Ctrl+h/j/k/l between docks, then keys inside them</em>
</p>

## Configuration

GodotHelix reads one `config.toml`-style file in
[Helix's remapping format](https://docs.helix-editor.com/remapping.html), plus
`[panel]` tables for Godot's docks and panels. Run `:config-new` to write an
annotated starter to `user://godot-helix.toml`, `:config-open` to open it, and
`:config-reload` after you save it; nothing reloads on its own.

```toml
[keys.normal]
"C-s" = ":w"                                        # save, as most editors do
F5 = ":run"
"A-x" = ["extend_line_below", "delete_selection"]
g = { q = ":wq" }                                   # add to the g menu

[keys.insert]
j = { k = "normal_mode" }                           # jk leaves Insert mode

[panel."dock.filesystem"]
n = "godotvim.fs.create"                            # keys outside the editor
a = false                                           # remove a shipped binding
```

Exactly one file is read, the first one found:

1. **Editor Settings > Plugins > GodotVim > Mapping > Config File Path**, if
   you set it
2. `res://.godot-helix.toml`, committed with the project
3. `user://godot-helix.toml`, in the project's user data folder

Problems are printed to Output and summarized in the status bar; a bad entry
costs only itself.

[Config reference](docs/REFERENCE.md#configtoml) ·
[Panel bindings](docs/REFERENCE.md#panel-key-bindings) ·
[All settings](docs/REFERENCE.md#settings) ·
[`.godot-helix.toml.example`](.godot-helix.toml.example)

## Locked down by default

GodotHelix is a native extension, so it ships restrictive:

- Shell execution is **Disabled**. `|`, `!`, `$`, their `A-` forms and `:sh`
  say "Shell commands are off" until you turn on **Security > Shell
  Execution**.
- File access is **ProjectOnly**. `:w {path}` and `:open` stay inside `res://`
  and `user://`.
- A `res://.godot-helix.toml` committed to the project is **Sandboxed**
  (**Security > Project Vimrc**): its remaps to `:` command lines, such as
  `":run"`, and its `[panel]` bindings are dropped and listed in Output. `Disabled` skips the file;
  `Trusted` loads all of it.

All three are settings, and a project cannot change them through its Editor
Settings overrides. [Security](docs/REFERENCE.md#security)

## The Android editor (experimental)

Godot's Android editor loads the same addon: install it as above, in the
project on the device. Support is experimental, and it is made for a hardware
keyboard, Bluetooth or USB.

- **Chords use Ctrl.** Android keeps Cmd and Meta for itself, so Godot never
  sees them: `C-w`, `C-r` and the rest are Ctrl. Alt (Option on a Mac
  keyboard) is Alt.
- **Esc may act only when you release it.** Keyboard apps such as SwiftKey
  take the press of Esc and pass on only the release, so a release that had
  no press counts as Esc. **`Ctrl+[`** is Esc too.
- **Back is Esc** in the script editor, the Back key and the back gesture
  alike. **Input > Back As Escape**, a setting only the Android editor lists,
  turns that off.
- **The on-screen keyboard works in Insert mode and in prompts only, and only
  as well as it can.** It sends every key as a change to the text, which
  Normal mode would run as commands, so it is off elsewhere, and off
  altogether while a hardware keyboard is connected. In Insert mode, tap the
  editor to bring it up; turning off word prediction in the keyboard app
  helps. It has no Esc, and Back closes it first: press Back again, or map a
  sequence such as `j = { k = "normal_mode" }` in `[keys.insert]`. Leaving
  Insert with Back after the keyboard was up can leave the keyboard app
  holding the input, so the next keys go through it, until you tap the
  editor. Leaving with `Ctrl+[` avoids that.
- **Touch.** A tap moves the cursor and a double tap selects a word, as a
  mouse click does, and a one-finger drag selects text rather than scrolling.
  The touch actions panel's Undo, Redo, Cut, Copy and Paste buttons send
  Ctrl+Z, Ctrl+Y, Ctrl+X, Ctrl+C and Ctrl+V, so they do what those keys do in
  the current mode: in Normal mode Ctrl+X decrements a number and Ctrl+C
  toggles a comment, as in Helix, while the others reach Godot. The panel
  hides while a hardware keyboard is connected.

To read GodotHelix's log on a computer, see
[docs/DEBUGGING.md](docs/DEBUGGING.md#in-the-android-editor).

## Cursor, status bar and gutter

A GLSL difference-blend shader draws the cursor over Godot's caret, so it
stays readable on any theme: a block in Normal and Select mode, a beam in
Insert mode and in prompts, each mode in its own colour. The status bar is a
floating overlay at the bottom right: the mode (`NOR`, `INS`, `SEL`), the keys
typed so far (`NOR  g`), the selection count (`NOR (3 cursors)`), prompts
(`:`, `search:`, `select:`, `split:`, `keep:`, `pipe:` ...), messages, and
`recording @q` while a macro records. The line-number column has four modes and
defaults to Hybrid; only the numbers change, so Godot's breakpoint and fold
gutters stay as they are.

[Status bar](docs/REFERENCE.md#status-bar) ·
[Line numbers](docs/REFERENCE.md#line-numbers) ·
[Cursor](docs/REFERENCE.md#cursor)

## Building from source

With a stable Rust toolchain on Linux, macOS or Windows:

```bash
git clone --depth 1 https://github.com/hmdfrds/godot-helix
cd godot-helix
./scripts/assemble-addon.sh
```

That builds the library and writes a ready-to-copy `dist/addons/godot_helix/`.
It is the same script the release workflow runs, so what you get is what a
release contains. What to expect from the build, and the per-platform notes,
are in [docs/BUILDING.md](docs/BUILDING.md).

## Troubleshooting

Settings live under **Editor Settings > Plugins > GodotVim**.

| Problem | What to check |
|---------|---------------|
| The plugin is not in the plugin list | `addons/godot_helix/` must hold `plugin.cfg`, `godot_helix.gdextension`, and `bin/` with the library for your platform. Release zips include it; a git clone does not. If `addons/` is missing entirely after an asset library install, **Ignore asset root** was unchecked. |
| No keys work at all | **Enabled** must be `true`. It is a per-user editor setting, so it applies to every project you open with this installation; **Project Settings > Plugins** turns the plugin off for one project only. **Cursor > Enabled** is a different setting and only affects the cursor overlay. |
| One key does nothing | Check **Input > Passthrough Keys**: a key listed there is handed straight to Godot. If the status bar shows an error such as "... is not available in Godot", the key needs something Godot does not have; see [Not available in Godot](docs/REFERENCE.md#not-available-in-godot). |
| A Ctrl key does Helix's thing, not Godot's | Helix binds `C-s`, `C-c`, `C-a`, `C-x`, `C-f`, `C-b`, `C-u`, `C-d`, `C-i` and `C-o` in Normal mode. Remap the key in `[keys.normal]`, for example `"C-s" = ":w"`, or list it in Passthrough Keys. |
| A key works on QWERTY but not for you | Layout matters. In `[panel]` tables the `physical` flag matches the US-QWERTY key position; without it the binding follows the character your layout produces. |
| A dock or panel key does nothing | Run `:panelmap` with no argument from the script editor. It lists every live binding by surface (`dock`, `dock.filesystem`, `panel`, and so on) plus every `[panel]` entry that was rejected and why. `:panelmap {key}` answers for the script editor only, because `:` only works there. |
| `config.toml` changes do nothing | Run `:config-reload` after saving; nothing watches the file. Only one file is read: if **Mapping > Config File Path** is set it wins, and `res://.godot-helix.toml` wins over `user://godot-helix.toml`. If **Security > Project Vimrc** is `Disabled`, a project file is skipped. Problems are listed in Output. |
| Remaps in a committed config are dropped | Under the default `Sandbox` policy, remaps in `res://.godot-helix.toml` to `:` command lines (`":run"`, `":w"`) are dropped and listed in Output. Remaps to command names still load. Put such remaps in a file you name in Config File Path, or set **Security > Project Vimrc** to `Trusted` for a project you trust. |
| The cursor does not render | The overlay uses a GLSL shader. Set **Cursor > Enabled** to `false` to fall back to Godot's caret. |
| macOS: held keys do not repeat | macOS's Press and Hold accent picker interferes. Run `defaults write org.godotengine.godot ApplePressAndHoldEnabled -bool false` in Terminal and restart Godot. |
| The keys work in the shader editor | Intentional: GodotHelix attaches to every `CodeEdit` in the editor. `:w`, `:wq` and `:x` stop there with `E382` instead of saving, because they save the script editor's current script; save a shader with the Shader Editor's own Save. |
| A headless `godot --import` of a fresh checkout crashes on exit (signal 11, exit code 134) | A Godot bug that hits any GDExtension that registers classes ([godotengine/godot#111048](https://github.com/godotengine/godot/issues/111048)). Run the import a second time: `.godot/extension_list.cfg` then lists the extension and Godot exits cleanly. |

**Filing a bug.** Set **Log Level** to `Debug`, reproduce the problem, and paste
the Output panel into the issue. Include your Godot version, your OS and your
keyboard layout. [docs/DEBUGGING.md](docs/DEBUGGING.md) has ready-made `grep`
patterns for a long log.

## Docs

- [docs/REFERENCE.md](docs/REFERENCE.md), every key, command, setting and panel binding rule
- [docs/DEBUGGING.md](docs/DEBUGGING.md), reading a log and what to attach to a bug report
- [docs/BUILDING.md](docs/BUILDING.md), compiling the plugin yourself
- [`.godot-helix.toml.example`](.godot-helix.toml.example), an annotated starter config that ships with the addon
- [docs/UPGRADING.md](https://github.com/hmdfrds/godot-helix/blob/main/docs/UPGRADING.md), coming from GodotVim

## Architecture

```
+----------------+     +----------------------+     +--------------+
| Godot CodeEdit | <-> |      Controller      | <-> | Helix engine |
|                |     | src/helix_controller |     |  src/helix   |
+----------------+     +----------------------+     +--------------+
```

The Helix engine in `src/helix/` is plain Rust with no Godot dependency: it
holds the text, the selections, the keymaps and the registers, and turns each
key into effects (edits, selection changes, messages, requests to the host).
The controller in `src/helix_controller/` feeds it keys from Godot, mirrors its
edits and selections into the `CodeEdit`, and in Insert mode lets Godot type
and catches the engine up from the editor's text.

## License

[MIT](LICENSE)
