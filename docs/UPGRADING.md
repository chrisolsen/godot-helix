# Upgrading

Notes for people arriving from an older release. Nothing here applies to a
fresh install.

## From GodotVim to GodotHelix

GodotHelix replaces Vim emulation with
[Helix](https://docs.helix-editor.com/keymap.html)-style editing. The Vim
engine (the `vim-core` crate) is gone, and with it everything that configured
or extended Vim. Your keys, your config file and some settings change; the
install, the panel bindings, the Godot commands, the line numbers, the cursor
and the Android support carry over.

### The keys are Helix's

Helix selects first and acts second: `w` selects a word, then `d` deletes it;
`x` selects a line, then `d` deletes it. There is no operator-pending mode,
no Visual mode (Select mode, `v`, extends selections instead), no Replace
mode and no `:s`. The modes in the status bar are `NOR`, `INS` and `SEL`.
[docs/REFERENCE.md](REFERENCE.md) lists every key.

A few Vim habits and their Helix form:

| Vim | Helix |
|-----|-------|
| `dd` | `xd` |
| `dw`, `cw` | `wd`, `wc` (or `ec`) |
| `ci"` | `mi"c` |
| `yy`, `p` | `xy`, `p` |
| `V` | `x`, or `v` then motions |
| `:%s/a/b/g` | `%` `s` `a` Enter `c` `b` Esc |
| `gg`, `G` | `gg`, `ge` (or `G`) |
| `0`, `$` | `gh`, `gl` |
| `^` | `gs` |
| `>>` | `>` |
| `K` (docs) | `space k` |
| `Ctrl+W h/j/k/l` | unchanged: `C-w h/j/k/l` |
| `qq` ... `q`, `@q` | `"qQ` ... `Q`, `"qq` |
| `"+y` | `space y` (or `"+y`) |

### What is gone

- **The vimrc.** `.godot-vimrc` (project or user) is no longer read. Nor are
  `:source`, `:set` and its options, `:map` and the other mapping commands,
  `<Leader>`, abbreviations, `:if has('godot')`, filetype plugins, the twenty
  presets, the `:mappings` dialog and `:mkvimrc`.
- **Vim features.** Vim's register semantics (numbered registers, `".`
  as the last insert, the expression register), the undo tree (`g-`, `g+`,
  `:earlier`, `:later`, `:undolist`, `:undotree`), marks, fold commands,
  `:g`, `:v`, `:norm`, `:retab`, `textwidth` and `gq`, live `:s` preview,
  the yank highlight, surround's `ys`/`ds`/`cs` (Helix has `ms`, `md`, `mr`),
  `:action` and `<Action>(...)`.
- **Diagnostics commands.** `:vimdebug`, `:perf`, `:messages`, `:reg`,
  `:marks`, `:jumps`, `:changes`.

### Your config moves to `config.toml`

GodotHelix reads one TOML file in
[Helix's remapping format](https://docs.helix-editor.com/remapping.html):

1. the file named by **Mapping > Config File Path**, if set,
2. else `res://.godot-helix.toml` in the project,
3. else `user://godot-helix.toml`.

`:config-new` writes an annotated starter to `user://godot-helix.toml`;
`:config-reload` applies your edits. See
[config.toml](REFERENCE.md#configtoml). Translating the common vimrc lines:

```vim
" .godot-vimrc
let mapleader = " "
nnoremap <Leader>w :w<CR>
nnoremap <Leader>r :run<CR>
nnoremap <C-s> :w<CR>
inoremap jk <Esc>
vnoremap <C-c> y
panelunmap dock j
panelmap <physical> dock n godothelix.item.next
panelmap <physical> <void> <norepeat> panel <M-]> godothelix.focus.cycle_next
panelmap dock <C-d> godothelix.item.next count=10
```

```toml
# godot-helix.toml
[keys.normal]
space = { w = ":w", r = ":run" }   # added to space mode; Helix has no leader
"C-s" = ":w"

[keys.insert]
j = { k = "normal_mode" }

[keys.select]
"C-c" = "yank"

[panel.dock]
j = false
n = { action = "godothelix.item.next", flags = ["physical"] }
"C-d" = { action = "godothelix.item.next", params = { count = 10 } }

[panel.panel]
"A-]" = { action = "godothelix.focus.cycle_next", flags = ["physical", "void", "norepeat"] }
```

- `nnoremap` and `nmap` become `[keys.normal]`, `vnoremap` becomes
  `[keys.select]`, `inoremap` becomes `[keys.insert]`. There is no
  recursive form: a value names commands, not keys to type.
- A right-hand side that typed Vim keys has to be rewritten as Helix
  command names (`"extend_line_below"`, `["extend_line_below",
  "delete_selection"]`) or as a `:` command line (`":w"`, `":run"`).
- `<Leader>x` becomes a key in a menu, usually `space`: `space = { x = ... }`
  adds `space x` and keeps the rest of space mode.
- An Insert-mode sequence such as `jk` is a nested table. Godot types the `j`
  and GodotHelix removes it again when the `k` follows. There is no
  `timeoutlen` in the editor: the next key decides.
- `panelunmap <surface> <key>` becomes `<key> = false` in
  `[panel.<surface>]`; `panelmap` becomes an entry whose value is the action
  id, or a table with `action`, `flags` (without angle brackets) and `params`
  (`count=10` becomes `params = { count = 10 }`). Key names use Helix's
  spelling: `<C-d>` is `"C-d"`, `<M-]>` is `"A-]"`, `<CR>` is `"ret"`, `<Esc>`
  is `"esc"`, and a sequence such as `dd` is `"d d"`. Quote surface names with
  a dot: `[panel."dock.filesystem"]`. `:panelmap` still prints bindings in the
  old line form.

You can delete your `.godot-vimrc` files once you have moved what you need.

### The project config sandbox

**Security > Project Config** now governs `res://.godot-helix.toml`, with the
same three values: `Disabled` does not read it; `Sandbox` (the default) loads
it but drops remaps to `:` command lines and its `[panel]` bindings, since
those can run the game, reach the shell, or run dock actions such as
deleting files; `Trusted` loads everything. Your own file (Config File Path,
or `user://godot-helix.toml`) always loads in full.

### Settings

Removed, because they configured Vim: Scroll Off, Textwidth, Clipboard
Enabled, Ignore Case, Smart Case (Helix search is always smart-case), Filetype
Plugin, Inccommand, Highlight Yank Duration, the Replace-mode and
Operator-pending cursor colours, and the Replace-mode status bar colour. Their
stored values are ignored; you can delete the lines for them from
`editor_settings-4.tres` if you want a clean file.

Kept, with the same keys and values: Enabled, Log Level, Line Number Mode,
the cursor settings, Timeoutlen (now only for multi-key panel bindings),
Config File Path (now naming a TOML file), Passthrough Keys, Back As Escape,
Shell Execution, File Access Scope, Project Config, and the status bar colours.
The "Visual" colours now colour Select mode, and the "Command" colours colour
open prompts. Underline Height is kept but has no effect: no mode draws an
underline cursor.

### Replacing the GodotVim addon

GodotHelix installs as `addons/godot_helix/` (library `libgodot_helix`,
plugin entry **GodotHelix**). A project can load only one of the two: both
register the same Godot classes, and a second copy fails with "Attempt to
register extension class ... which appears to be already registered". With
the editor closed:

1. Delete `addons/godot_vim/`, and any other copy of it in the project. Godot
   loads every `.gdextension` file it finds, whatever the folder is called; a
   folder is skipped only if it holds a `.gdignore` file.
2. Delete `.godot/extension_list.cfg`. Godot rebuilds it on the next start.
3. Copy in `addons/godot_helix/`.
4. Start the editor and enable **GodotHelix** in Project > Project Settings >
   Plugins. In `project.godot`, `[editor_plugins]` should list only
   `res://addons/godot_helix/plugin.cfg`.

### Settings and names

- **Editor Settings** move from **Plugins > GodotVim** to **Plugins >
  GodotHelix** on the first start, values included. Project Vimrc is now
  **Project Config** (`plugins/GodotHelix/security/project_config`), with the
  same values.
- **Panel action ids** are `godothelix.*` (for example `godothelix.fs.create`),
  formerly `godotvim.*`. Write the new names in `[panel]` tables.
- A project that overrides one of these settings in `[editor_overrides]` must
  use the new keys.

## Older GodotVim releases

The per-release notes for GodotVim v0.x to v1.9.3 described Vim behaviour that
no longer exists, and have been removed. What still holds from them:

- **Restart the editor after replacing the addon or rebuilding its library.**
  The library does not reload while the editor runs.
- **Building from source needs Rust 1.94 or newer.**
- **A project cannot change the security settings.** Shell Execution, File
  Access Scope, Project Config and Config File Path always come from your own
  Editor Settings; a project's `[editor_overrides]` entry for one is ignored
  and Output shows a warning.
- **The completion popup follows Godot.** Enter and Tab accept the
  highlighted row as Editor Settings > Shortcuts says (Completion Accept,
  Completion Replace), and the popup opens after Code Complete Delay.
- **`:w` saves only the script editor's current script.** In the Shader
  Editor it stops with `E382`. `:q!` puts the file's text from disk back into
  the script before closing.
- **The line-number column keeps Godot's own gutters**, and Show Line Numbers
  turns it on and off.
- **Coming from v0.x**: remove the old `addons/godot_vim/` folder before
  installing. Old v0.x keys in your editor settings are harmless and ignored.
  The settings file is `%APPDATA%\Godot\editor_settings-4.tres` on Windows,
  `~/.config/godot/editor_settings-4.tres` on Linux and
  `~/Library/Application Support/Godot/editor_settings-4.tres` on macOS.
