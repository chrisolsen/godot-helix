# GodotHelix Reference

Everything GodotHelix does: modes, every default key, registers, search, the
`:` commands, the Godot commands, `config.toml`, the panel key bindings, the
settings and the security model. For a quick overview, see the
[README](../README.md). The keymap follows
[Helix's default keymap](https://docs.helix-editor.com/keymap.html); this page
says where GodotHelix differs from it.

---

## Table of Contents

- [Modes](#modes)
- [How keys reach the editor](#how-keys-reach-the-editor)
- [Normal mode](#normal-mode)
- [Select mode](#select-mode)
- [Goto mode (`g`)](#goto-mode-g)
- [Match mode (`m`)](#match-mode-m)
- [View mode (`z` and `Z`)](#view-mode-z-and-z)
- [Window mode (`Ctrl-w`)](#window-mode-ctrl-w)
- [Space mode](#space-mode)
- [Unimpaired (`[` and `]`)](#unimpaired--and-)
- [Insert mode](#insert-mode)
- [Not available in Godot](#not-available-in-godot)
- [Registers and macros](#registers-and-macros)
- [Search and prompts](#search-and-prompts)
- [`:` commands](#-commands)
- [Godot commands](#godot-commands)
- [config.toml](#configtoml)
- [Panel key bindings](#panel-key-bindings)
- [Settings](#settings)
- [Security](#security)
- [Status bar](#status-bar)
- [Line numbers](#line-numbers)
- [Cursor](#cursor)

---

## Modes

| Mode | Status bar | Enter with | Leave with | Cursor |
|------|-----------|------------|------------|--------|
| Normal | `NOR` | `Esc` | | Block |
| Insert | `INS` | `i`, `a`, `I`, `A`, `o`, `O`, `c` | `Esc` | Beam |
| Select | `SEL` | `v` | `v`, `Esc` | Block |

As in Helix, every command acts on the current **selections**. In Normal mode
there is always at least a one-character selection under the cursor; motions
such as `w` replace it, and in Select mode they extend it. `d`, `c`, `y` and
the rest then act on what is selected.

A prompt (`:`, `/`, `s`, `|` and the others) is not a mode of its own: it
opens on the status bar over whatever mode you were in.

---

## How keys reach the editor

- **Normal and Select mode.** Every key goes to GodotHelix. A key with no
  binding that carries Ctrl or Alt, or a function key, is handed to Godot, so
  F5, Ctrl+Z, Ctrl+Y and your own editor shortcuts keep working where Helix
  binds nothing. An unbound plain key is swallowed, so it never types into
  the buffer.
- **Insert mode.** Godot types the text, so its auto-indent, auto-closing
  brackets and code completion work exactly as with the plugin off. Only the
  keys bound in the [Insert keymap](#insert-mode) reach GodotHelix; Enter,
  Tab, Backspace, Delete and the arrow keys are Godot's.
- **Passthrough Keys** (see [Settings](#settings)) are handed to Godot in
  every mode.
- **Outside the script editor** (docks, panels, the completion popup), keys
  go through the [panel key bindings](#panel-key-bindings).

Key names in this page and in `config.toml` use Helix's notation: `C-x` is
Ctrl+x, `A-x` is Alt+x, `S-tab` is Shift+Tab, and a shifted character is
written as itself (`X`, `?`). Named keys are `esc`, `ret`, `tab`,
`backspace`, `del`, `ins`, `up`, `down`, `left`, `right`, `home`, `end`,
`pageup`, `pagedown`, `space`, `minus`, `lt`, `gt` and `F1` to `F12`. Meta
(Cmd) chords are never GodotHelix's; they always go to Godot.

A count goes before a command: `3w`, `5x`, `2p`. The keys typed so far show in
the status bar, such as `NOR  g` or `NOR  3`. A pending minor mode (`g`,
`space`, ...) waits for its next key indefinitely, as in Helix; `Esc` or any
unbound key closes it.

---

## Normal mode

Command names are the ones `config.toml` uses. "Not available" means the key
shows an error in the status bar instead; see
[Not available in Godot](#not-available-in-godot).

### Movement

| Key | Command | Does |
|-----|---------|------|
| `h`, `left` | `move_char_left` | Move left |
| `j`, `down` | `move_visual_line_down` | Move down |
| `k`, `up` | `move_visual_line_up` | Move up |
| `l`, `right` | `move_char_right` | Move right |
| `w` | `move_next_word_start` | Select to the start of the next word |
| `b` | `move_prev_word_start` | Select to the start of the previous word |
| `e` | `move_next_word_end` | Select to the end of the next word |
| `W` | `move_next_long_word_start` | Same as `w`, for WORDs (split on whitespace only) |
| `B` | `move_prev_long_word_start` | Same as `b`, for WORDs |
| `E` | `move_next_long_word_end` | Same as `e`, for WORDs |
| `t{c}` | `find_till_char` | Select up to the next `{c}` |
| `f{c}` | `find_next_char` | Select up to and including the next `{c}` |
| `T{c}` | `till_prev_char` | Select back to just after the previous `{c}` |
| `F{c}` | `find_prev_char` | Select back to and including the previous `{c}` |
| `G` | `goto_line` | Go to line `[count]`; without a count, the last line |
| `A-.` | `repeat_last_motion` | Repeat the last `f`/`t`/`F`/`T` or `]p`/`[p` |
| `home` | `goto_line_start` | Go to the start of the line |
| `end` | `goto_line_end` | Go to the end of the line |
| `C-b`, `pageup` | `page_up` | Move a page up |
| `C-f`, `pagedown` | `page_down` | Move a page down |
| `C-u` | `page_cursor_half_up` | Move half a page up |
| `C-d` | `page_cursor_half_down` | Move half a page down |
| `C-i`, `tab` | `jump_forward` | Forward in the jumplist |
| `C-o` | `jump_backward` | Back in the jumplist |
| `C-s` | `save_selection` | Save the selection to the jumplist |

The jumplist belongs to the file: `C-o` and `C-i` do not switch script tabs.
`gg`, `G`, `ge`, `%`, searches and `:N` add to it.

### Changes

| Key | Command | Does |
|-----|---------|------|
| `r{c}` | `replace` | Replace every selected character with `{c}` |
| `R` | `replace_with_yanked` | Replace the selections with the yanked text |
| `~` | `switch_case` | Switch the case of the selected text |
| `` ` `` | `switch_to_lowercase` | Lower-case the selected text |
| ``A-` `` | `switch_to_uppercase` | Upper-case the selected text |
| `i` | `insert_mode` | Insert before the selection |
| `a` | `append_mode` | Insert after the selection |
| `I` | `insert_at_line_start` | Insert at the first non-blank of the line |
| `A` | `insert_at_line_end` | Insert at the end of the line |
| `o` | `open_below` | Open a new line below |
| `O` | `open_above` | Open a new line above |
| `.` | `repeat_last_insert` | Repeat the last insert |
| `u` | `undo` | Undo |
| `U` | `redo` | Redo |
| `A-u` | `earlier` | Same as `u` (there is no time-based history) |
| `A-U` | `later` | Same as `U` |
| `y` | `yank` | Yank the selections |
| `p` | `paste_after` | Paste after the selection |
| `P` | `paste_before` | Paste before the selection |
| `"{r}` | `select_register` | Use register `{r}` for the next command |
| `>` | `indent` | Indent the selected lines |
| `<` | `unindent` | Unindent the selected lines |
| `=` | `format_selections` | Run Godot's **Auto Indent** (`script_text_editor/auto_indent`) |
| `d` | `delete_selection` | Delete the selections, yanking them |
| `A-d` | `delete_selection_noyank` | Delete without yanking |
| `c` | `change_selection` | Delete the selections and enter Insert mode |
| `A-c` | `change_selection_noyank` | Change without yanking |
| `C-a` | `increment` | Add `[count]` to the number at or after the cursor |
| `C-x` | `decrement` | Subtract `[count]` from it |
| `Q` | `record_macro` | Start or stop recording a macro |
| `q` | `replay_macro` | Replay a macro |
| `\|` | `shell_pipe` | Pipe each selection through a shell command and replace it with the output |
| `A-\|` | `shell_pipe_to` | Pipe each selection into a shell command and ignore the output |
| `!` | `shell_insert_output` | Insert a shell command's output before each selection |
| `A-!` | `shell_append_output` | Append a shell command's output after each selection |
| `$` | `shell_keep_pipe` | Keep the selections for which a shell command exits 0 |

The shell keys run only when **Shell Execution** is `Enabled`; see
[Security](#security).

`.` repeats the last insert by replaying its keys, including the command that
entered Insert mode (`i`, `o`, `c`, ...). Text that Godot inserted when you
accepted a completion is not replayed as the completed text; only the keys
you typed are.

`u` and `U` are GodotHelix's own history: one step per insert, and one per
command outside Insert mode. Ctrl+Z and Ctrl+Y are not bound, so they reach
Godot and run its own undo and redo.

### Selection manipulation

| Key | Command | Does |
|-----|---------|------|
| `s` | `select_regex` | Select every regex match inside the selections |
| `S` | `split_selection` | Split the selections on a regex |
| `A-s` | `split_selection_on_newline` | Split the selections into lines |
| `A-minus` | `merge_selections` | Merge the selections into one |
| `A-_` | `merge_consecutive_selections` | Merge selections that touch |
| `&` | `align_selections` | Align the selections in a column (each on its own line) |
| `_` | `trim_selections` | Trim whitespace from the ends of the selections |
| `;` | `collapse_selection` | Collapse each selection to its cursor |
| `A-;` | `flip_selections` | Swap each selection's cursor and anchor |
| `A-:` | `ensure_selections_forward` | Make every selection forward |
| `,` | `keep_primary_selection` | Keep only the primary selection |
| `A-,` | `remove_primary_selection` | Drop the primary selection |
| `C` | `copy_selection_on_next_line` | Copy the selection to the next line (adds a cursor) |
| `A-C` | `copy_selection_on_prev_line` | Copy the selection to the previous line |
| `(` | `rotate_selections_backward` | Make the previous selection primary |
| `)` | `rotate_selections_forward` | Make the next selection primary |
| `A-(` | `rotate_selection_contents_backward` | Rotate the selections' contents backward |
| `A-)` | `rotate_selection_contents_forward` | Rotate the selections' contents forward |
| `%` | `select_all` | Select the whole file |
| `x` | `extend_line_below` | Select the line; again to extend by a line |
| `X` | `extend_to_line_bounds` | Extend the selections to whole lines |
| `A-x` | `shrink_to_line_bounds` | Shrink the selections to whole lines |
| `J` | `join_selections` | Join the selected lines |
| `A-J` | `join_selections_space` | Join the lines and select the inserted spaces |
| `K` | `keep_selections` | Keep the selections that match a regex |
| `A-K` | `remove_selections` | Drop the selections that match a regex |
| `C-c` | `toggle_comments` | Comment or uncomment the selected lines |
| `A-o`, `A-up` | `expand_selection` | Grow to the enclosing bracket or quote pair (inside, then around, then the next pair out) |
| `A-i`, `A-down` | `shrink_selection` | Undo the last `A-o` |
| `A-p`, `A-left` | `select_prev_sibling` | Not available |
| `A-n`, `A-right` | `select_next_sibling` | Not available |
| `A-a` | `select_all_siblings` | Not available |
| `A-I`, `A-S-down` | `select_all_children` | Not available |
| `A-e` | `move_parent_node_end` | Not available |
| `A-b` | `move_parent_node_start` | Not available |

`A-o` and `A-i` work on bracket and quote pairs, since Godot has no syntax
tree to expand along. `C-c` uses the script's line-comment token (`#` for
GDScript, `//` for shaders and C#).

The status bar shows how many selections there are, as `NOR (3 cursors)`.
Mouse clicks and drags set the selection; a drag in Normal mode makes a
selection, as in Helix. Alt+click carets that Godot adds become extra
selections.

### Search

| Key | Command | Does |
|-----|---------|------|
| `/` | `search` | Search forward |
| `?` | `rsearch` | Search backward |
| `n` | `search_next` | Select the next match |
| `N` | `search_prev` | Select the previous match |
| `*` | `search_selection_detect_word_boundaries` | Use the selections as the search pattern, with word boundaries |
| `A-*` | `search_selection` | Use the selections as the search pattern |

See [Search and prompts](#search-and-prompts).

### Modes and menus

| Key | Command or menu | Does |
|-----|-----------------|------|
| `v` | `select_mode` | Enter Select mode |
| `:` | `command_mode` | Open the `:` prompt |
| `esc` | `normal_mode` | In Normal mode, drop a register chosen with `"` |
| `g` | menu | [Goto mode](#goto-mode-g) |
| `m` | menu | [Match mode](#match-mode-m) |
| `z` | menu | [View mode](#view-mode-z-and-z) |
| `Z` | menu | Sticky view mode: stays open until `Esc` |
| `C-w` | menu | [Window mode](#window-mode-ctrl-w) |
| `space` | menu | [Space mode](#space-mode) |
| `[`, `]` | menus | [Unimpaired](#unimpaired--and-) |

---

## Select mode

Select mode (`SEL`) has Normal mode's keys, with every motion extending the
selection instead of replacing it:

| Normal command | Becomes in Select mode |
|----------------|------------------------|
| `move_char_left`, `move_char_right` | `extend_char_left`, `extend_char_right` |
| `move_visual_line_down`, `move_visual_line_up` | `extend_visual_line_down`, `extend_visual_line_up` |
| `move_line_down`, `move_line_up` | `extend_line_down`, `extend_line_up` |
| `move_next_word_start`, `move_prev_word_start`, `move_next_word_end` | `extend_next_word_start`, `extend_prev_word_start`, `extend_next_word_end` |
| the three long-word motions | `extend_next_long_word_start`, `extend_prev_long_word_start`, `extend_next_long_word_end` |
| `find_till_char`, `find_next_char`, `till_prev_char`, `find_prev_char` | `extend_till_char`, `extend_next_char`, `extend_till_prev_char`, `extend_prev_char` |
| `goto_line_start`, `goto_line_end`, `goto_first_nonwhitespace` | `extend_to_line_start`, `extend_to_line_end`, `extend_to_first_nonwhitespace` |
| `goto_file_start`, `goto_last_line`, `goto_line`, `goto_column` | `extend_to_file_start`, `extend_to_last_line`, `extend_to_line`, `extend_to_column` |
| `search_next`, `search_prev` | `extend_search_next`, `extend_search_prev`: add the match as a new selection |

Paging, `gt`/`gc`/`gb`, `g.`, `mm`, `]p`/`[p` and `:N` extend in Select mode
too, and `mi`/`ma` add the text object to the selection. `v` and `Esc` go back
to Normal mode.

---

## Goto mode (`g`)

| Key | Command | Does |
|-----|---------|------|
| `g` | `goto_file_start` | Go to the first line, or line `[count]` |
| `\|` | `goto_column` | Go to column `[count]` (the first without one) |
| `e` | `goto_last_line` | Go to the last line |
| `f` | `goto_file` | Not available |
| `h` | `goto_line_start` | Go to the start of the line |
| `l` | `goto_line_end` | Go to the end of the line |
| `s` | `goto_first_nonwhitespace` | Go to the first non-blank of the line |
| `t` | `goto_window_top` | Go to the top of the screen |
| `c` | `goto_window_center` | Go to the middle of the screen |
| `b` | `goto_window_bottom` | Go to the bottom of the screen |
| `d` | `goto_definition` | Godot's go to definition |
| `y` | `goto_type_definition` | Godot's go to definition (Godot has one lookup) |
| `r` | `goto_reference` | Not available |
| `i` | `goto_implementation` | Godot's go to definition |
| `a` | `goto_last_accessed_file` | Godot's **Go to Previous** in the script history (`script_editor/history_previous`) |
| `m` | `goto_last_modified_file` | Not available |
| `n` | `goto_next_buffer` | Next script tab |
| `p` | `goto_previous_buffer` | Previous script tab |
| `.` | `goto_last_modification` | Go to the last change in this file |
| `j` | `move_line_down` | Move down |
| `k` | `move_line_up` | Move up |
| `w` | `goto_word` | Not available (jump labels) |

---

## Match mode (`m`)

| Key | Command | Does |
|-----|---------|------|
| `m` | `match_brackets` | Go to the matching bracket |
| `s{c}` | `surround_add` | Surround the selections with `{c}` and its pair |
| `r{from}{to}` | `surround_replace` | Replace the surrounding `{from}` pair with `{to}` |
| `d{c}` | `surround_delete` | Delete the surrounding `{c}` pair |
| `a{obj}` | `select_textobject_around` | Select around a text object |
| `i{obj}` | `select_textobject_inner` | Select inside a text object |

Text objects: `w` (word), `W` (WORD), `p` (paragraph), `m` (the closest
surrounding pair of any kind), `(`, `[`, `{`, `<` (or their closing
characters), and the quotes `"`, `'` and `` ` ``. A count picks an outer pair:
`2mi(`. Helix's tree-sitter objects (`f`, `t`, `a`, `c`, `T`, `e`, `x`, `g`)
select nothing.

---

## View mode (`z` and `Z`)

`Z` opens the same menu as `z` but keeps it open after each key, so `Zjjj`
scrolls three lines; `Esc` closes it.

| Key | Command | Does |
|-----|---------|------|
| `z`, `c` | `align_view_center` | Centre the line in the view |
| `t` | `align_view_top` | Put the line at the top of the view |
| `b` | `align_view_bottom` | Put the line at the bottom of the view |
| `m` | `align_view_middle` | Keeps the cursor in view (Godot's editor has no horizontal centring here) |
| `j`, `down` | `scroll_down` | Scroll down a line |
| `k`, `up` | `scroll_up` | Scroll up a line |
| `C-f`, `pagedown` | `page_down` | Move a page down |
| `C-b`, `pageup` | `page_up` | Move a page up |
| `C-d` | `page_cursor_half_down` | Move half a page down |
| `C-u` | `page_cursor_half_up` | Move half a page up |

---

## Window mode (`Ctrl-w`)

Godot's script editor has no window splits, so window mode moves focus
between Godot's panels instead. The same keys work under `space w`.

| Key | Command | Does |
|-----|---------|------|
| `w`, `C-w` | `rotate_view` | Move focus to the next panel (`godothelix.focus.cycle_next`) |
| `h`, `C-h`, `left` | `jump_view_left` | Move focus to the panel on the left |
| `j`, `C-j`, `down` | `jump_view_down` | Move focus to the panel below |
| `k`, `C-k`, `up` | `jump_view_up` | Move focus to the panel above |
| `l`, `C-l`, `right` | `jump_view_right` | Move focus to the panel on the right |
| `q`, `C-q` | `wclose` | Close the script tab (`script_editor/close_file`) |
| `v`, `C-v` | `vsplit` | Not available |
| `s`, `C-s` | `hsplit` | Not available |
| `f` | `goto_file_hsplit` | Not available |
| `F` | `goto_file_vsplit` | Not available |
| `o`, `C-o` | `wonly` | Not available |
| `H`, `J`, `K`, `L` | `swap_view_*` | Not available |

In Normal and Select mode, `C-h`, `C-j`, `C-k` and `C-l` move focus between
panels directly too; that is a [panel binding](#panel-key-bindings) on the
`panel` surface.

---

## Space mode

| Key | Command | Does |
|-----|---------|------|
| `f` | `file_picker` | Godot's **Quick Open** (`editor/quick_open`) |
| `F` | `file_picker_in_current_directory` | Godot's **Quick Open** |
| `b` | `buffer_picker` | Godot's **Quick Open Script** (`editor/quick_open_script`) |
| `j` | `jumplist_picker` | Not available |
| `g` | `changed_file_picker` | Not available |
| `k` | `hover` | Godot's documentation tooltip for the symbol under the cursor |
| `s` | `symbol_picker` | Godot's **Go to Function** (`script_text_editor/goto_function`) |
| `S` | `workspace_symbol_picker` | Not available |
| `d` | `diagnostics_picker` | Not available |
| `D` | `workspace_diagnostics_picker` | Not available |
| `r` | `rename_symbol` | Not available |
| `a` | `code_action` | Not available |
| `h` | `select_references_to_symbol_under_cursor` | Not available |
| `'` | `last_picker` | Not available |
| `/` | `global_search` | Godot's **Find in Files** (`script_editor/find_in_files`) |
| `?` | `command_palette` | Godot's **Command Palette** (`editor/command_palette`) |
| `c` | `toggle_comments` | Comment or uncomment the selected lines |
| `C` | `toggle_block_comments` | Same as `c`: line comments |
| `A-c` | `toggle_line_comments` | Same as `c` |
| `p` | `paste_clipboard_after` | Paste the system clipboard after the selection |
| `P` | `paste_clipboard_before` | Paste the system clipboard before the selection |
| `y` | `yank_to_clipboard` | Yank the selections to the system clipboard |
| `Y` | `yank_main_selection_to_clipboard` | Yank the primary selection to the system clipboard |
| `R` | `replace_selections_with_clipboard` | Replace the selections with the system clipboard |
| `w` | menu | [Window mode](#window-mode-ctrl-w) |

---

## Unimpaired (`[` and `]`)

| Key | Command | Does |
|-----|---------|------|
| `]p`, `[p` | `goto_next_paragraph`, `goto_prev_paragraph` | Next or previous paragraph |
| `]space`, `[space` | `add_newline_below`, `add_newline_above` | Add `[count]` blank lines below or above |
| `]d`, `[d`, `]D`, `[D` | `goto_next_diag`, `goto_prev_diag`, `goto_last_diag`, `goto_first_diag` | Not available |
| `]f`, `[f` | `goto_next_function`, `goto_prev_function` | Not available |
| `]t`, `[t` | `goto_next_class`, `goto_prev_class` | Not available |
| `]a`, `[a` | `goto_next_parameter`, `goto_prev_parameter` | Not available |
| `]c`, `[c` | `goto_next_comment`, `goto_prev_comment` | Not available |
| `]T`, `[T` | `goto_next_test`, `goto_prev_test` | Not available |
| `]g`, `[g`, `]G`, `[G` | `goto_next_change`, `goto_prev_change`, `goto_last_change`, `goto_first_change` | Not available |

---

## Insert mode

Godot types every key that is not bound here, with its own auto-indent,
auto-closing brackets and completion.

| Key | Command | Does |
|-----|---------|------|
| `esc` | `normal_mode` | Back to Normal mode (also closes the completion popup) |
| `C-s` | `commit_undo_checkpoint` | Start a new undo step |
| `C-x` | `completion` | Open Godot's completion popup |
| `C-r{r}` | `insert_register` | Insert the contents of register `{r}` |
| `C-w`, `A-backspace` | `delete_word_backward` | Delete the word before the cursor |
| `A-d`, `A-del` | `delete_word_forward` | Delete the word after the cursor |
| `C-u` | `kill_to_line_start` | Delete to the start of the line |
| `C-k` | `kill_to_line_end` | Delete to the end of the line |
| `C-h` | `delete_char_backward` | Delete the character before the cursor |
| `C-d` | `delete_char_forward` | Delete the character after the cursor |
| `C-j` | `insert_newline` | Insert a newline |

### The completion popup

The popup opens and behaves as with the plugin off: after **Code Complete
Delay** (Editor Settings > Text Editor > Completion) from the last character
you typed, or at once with Ctrl+Space (Godot's Completion Query) or `C-x`.
Godot's own popup keys (Enter, Tab, the arrows, Page Up and Page Down) do
what **Editor Settings > Shortcuts** says for Completion Accept, Completion
Replace and the `ui_*` actions. GodotHelix adds four keys:

| Key | While in Insert mode |
|-----|----------------------|
| `C-n` | Next candidate, opening the popup if it is closed |
| `C-p` | Previous candidate, opening the popup if it is closed |
| `C-y` | Accept the highlighted candidate |
| `C-e` | Close the popup and stay in Insert mode |
| `Esc` | Close the popup and leave Insert mode, in one press |

The four are [panel bindings](#panel-key-bindings) on the `editor.completion`
surface, so they can be removed or moved like any other. For a first `Esc`
that only closes the popup:

```toml
[panel."editor.completion"]
esc = "godothelix.completion.dismiss"
```

### Sequences in Insert mode

A key sequence in `[keys.insert]`, such as `j = { k = "normal_mode" }`, works
with Godot doing the typing: Godot types the `j` as usual, and if `k` follows,
the `j` is deleted again and the command runs. If any other key follows, the
`j` stays. There is no timeout: the next key decides.

---

## Not available in Godot

These keys exist in Helix's keymap but need something Godot's editor does
not offer. They show an error in the status bar and change nothing.

| What | Keys | Message |
|------|------|---------|
| Syntax-tree commands | `A-p`, `A-n`, `A-a`, `A-I`, `A-e`, `A-b`, `]f` `[f`, `]t` `[t`, `]a` `[a`, `]c` `[c`, `]T` `[T` | Syntax-tree commands need tree-sitter, which Godot does not provide |
| Jump labels | `gw` | Jump labels (gw) are not supported |
| Change navigation | `]g` `[g` `]G` `[G` | Change navigation is not supported |
| Window splits | `C-w` / `space w`: `v`, `s`, `f`, `F`, `o`, `H`, `J`, `K`, `L` | names the feature, "... is not available in Godot" |
| Pickers | `space j`, `space g`, `space S`, `space d`, `space D`, `space '` | the same |
| Language server | `space r` (rename), `space a` (code actions), `space h` and `gr` (references) | the same |
| Files | `gf` (go to file), `gm` (last modified file) | the same |
| Diagnostics | `]d` `[d` `]D` `[D` | the same |

`A-o` and `A-i` (expand and shrink selection) do work, by bracket and quote
pairs instead of the syntax tree.

---

## Registers and macros

Choose a register with `"` before a command: `"ay`, `"ap`, `"aQ`.

| Register | Holds |
|----------|-------|
| `"` | The default for `y`, `d`, `c`, `p`, `P` and `R` |
| `/` | The last search pattern; `n` and `N` read it |
| `_` | The black hole: writing discards, reading is empty |
| `+`, `*` | The system clipboard |
| `#` | Read-only: the selection numbers, `1`, `2`, ... |
| `.` | Read-only: the selected text |
| `@` | The default macro register |
| any other character | A register of your own |

Yanking several selections stores one value per selection, and pasting with
the same number of selections puts each value back in its own place.

`space y`, `space Y`, `space p`, `space P` and `space R` use the system
clipboard (`+`) without a `"`.

**Macros.** `Q` starts recording into `@` (or into `"{r}Q`'s register), and the
status bar shows `recording @q` meanwhile; `Q` again stops. `q` replays `@`,
`"{r}q` replays another, and a count repeats it. Macros are kept apart from
the text registers, so `"ay` does not overwrite a macro recorded with `"aQ`.
Recording keeps the keys you pressed, so text Godot typed in Insert mode is
replayed from those keys.

---

## Search and prompts

`/` and `?` open the `search:` and `rsearch:` prompts. The pattern is a regular
expression in the syntax of Rust's
[`regex`](https://docs.rs/regex/latest/regex/#syntax) crate (much like
Helix's), and the search is **smart-case**, always: an all-lowercase pattern
ignores case, a pattern with an upper-case letter does not. While you type,
the primary selection moves to the first match. Enter keeps it and stores the
pattern in `/` (or in the register chosen with `"`); a search wraps around the
end of the file and says so.

The other prompts: `s` (`select:`), `S` (`split:`), `K` (`keep:`), `A-K`
(`remove:`), and the shell prompts `|` (`pipe:`), `A-|` (`pipe-to:`), `!`
(`insert-output:`), `A-!` (`append-output:`) and `$` (`keep-pipe:`).

Keys in a prompt:

| Key | Does |
|-----|------|
| `Enter` | Run it |
| `Esc`, `C-c` | Cancel and restore the selection |
| `Backspace`, `C-h` | Delete a character; on an empty prompt, cancel |
| `Del`, `C-d` | Delete the character under the cursor |
| `left`, `C-b` / `right`, `C-f` | Move a character |
| `home`, `C-a` / `end`, `C-e` | Go to the start / end |
| `C-left`, `A-b` / `C-right`, `A-f` | Move a word |
| `C-w`, `A-backspace`, `C-backspace` | Delete the word before the cursor |
| `A-d`, `A-del`, `C-del` | Delete the word after the cursor |
| `C-u` / `C-k` | Delete to the start / end |
| `C-r{r}` | Insert register `{r}` |
| `C-s` | Insert the word under the cursor |
| `up`, `C-p` / `down`, `C-n` | Older / newer history; `:` has its own history, the other prompts share one |

---

## `:` commands

`:` opens the command prompt. A command's arguments are separated by spaces.

### Editing

| Command | Does |
|---------|------|
| `:{N}` | Go to line `{N}` |
| `:goto {N}`, `:g {N}` | Go to line `{N}` |
| `:sort` | Sort: with one selection, its lines; with several, the selections' contents among themselves |
| `:rsort` | The same, in reverse |
| `:undo`, `:u` | Undo |
| `:redo`, `:r` | Redo |
| `:echo {text}` | Show `{text}` in the status bar |
| `:yank-join [sep]` | Yank the selections joined with `[sep]` (a newline by default) into the chosen register (`"` by default) |
| `:clipboard-yank` | Yank the selections to the system clipboard |
| `:clipboard-yank-join [sep]` | Yank the selections, joined with `[sep]`, to the system clipboard |
| `:clipboard-paste-after` | Paste the system clipboard after the selections |
| `:clipboard-paste-before` | Paste the system clipboard before the selections |
| `:clipboard-paste-replace` | Replace the selections with the system clipboard |

The `primary-clipboard-*` forms of the last five are aliases of the
`clipboard-*` ones: Godot has one clipboard.

### Files and tabs

| Command | Does |
|---------|------|
| `:w`, `:write` | Save the current script |
| `:w {path}` | Write the text to `{path}`; outside `res://` and `user://` only when **File Access Scope** is `Unrestricted` |
| `:w!` | Save; with a path outside the project, also write through a symlink |
| `:wa`, `:write-all` | Save all scenes and scripts (Godot's save all) |
| `:q`, `:quit` | Close the script tab; refused while it has unsaved changes |
| `:q!` | Close it and discard its unsaved changes |
| `:wq`, `:x`, `:write-quit` | Save and close the tab (`!` forces) |
| `:qa`, `:quit-all` | Currently the same as `:q` (`!` forces) |
| `:wqa`, `:xa`, `:write-quit-all` | Currently the same as `:wq` |
| `:o {path}`, `:open`, `:e`, `:edit` | Open `{path}` in the script editor; `!` opens it even if the current tab has unsaved changes, and on the current file reloads it from disk |
| `:bc`, `:bclose`, `:buffer-close` | Close the script tab, as `:q` (`!` forces) |
| `:bn`, `:bnext`, `:buffer-next` | Next script tab |
| `:bp`, `:bprev`, `:buffer-previous` | Previous script tab |

`:w`, `:wq` and `:x` save only the script editor's current script. Typed in
another editor GodotHelix attaches to, such as the Shader Editor, they stop
with `E382` and write nothing; save a shader with the Shader Editor's own
Save. `:q!` puts the file's text from disk back into the script before
closing, so reopening it does not show the discarded text; in a built-in
script, a shader or a script with no file yet it refuses instead.

### Shell

| Command | Does |
|---------|------|
| `:sh {cmd}`, `:run-shell-command {cmd}` | Run `{cmd}` with `/bin/sh -c` (`cmd.exe /c` on Windows) |

Only when **Shell Execution** is `Enabled`. The first line of the output shows
in the status bar and all of it in Output; use `!` or `|` to bring output into
the buffer.

### Configuration

| Command | Does |
|---------|------|
| `:config-new` | Write the example config to `user://godot-helix.toml`; `:config-new!` overwrites an existing one |
| `:config-open` | Open `user://godot-helix.toml` |
| `:config-reload` | Read the active config again and apply it |
| `:panelmap` | Print every panel binding, and every rejected `[panel]` entry, to Output |
| `:panelmap {keys}` | Print how `{keys}` resolves in the script editor |

`:config-open` always opens the user file, even when the active config is the
project's `res://.godot-helix.toml` or the one named by Config File Path.

Every other command goes to the [Godot commands](#godot-commands). An unknown
command shows `no such command: {name}`.

---

## Godot commands

| Command | Alias | Does |
|---------|-------|------|
| `:run` | `:play` | Run the main scene (F5) |
| `:runcurrent` | `:playcurrent` | Run the current scene (F6) |
| `:stop` | | Stop the running scene |
| `:save` | | Save the current script |
| `:saveall` | | Save all scenes |
| `:savescene` | | Save the current scene |
| `:zen` | | Turn on distraction-free mode |
| `:unzen` | | Turn off distraction-free mode |
| `:GodotBreakpoint` | | Toggle a breakpoint on the cursor's line |
| `:GodotContinue` | `:cont` | Debugger: continue |
| `:GodotNext` | `:next` | Debugger: step over |
| `:GodotStepIn` | `:stepin` | Debugger: step into |
| `:GodotStepOut` | `:stepout` | Godot's debugger has no step out, so this continues and says so |
| `:GodotPause` | `:pause` | Debugger: pause |
| `:Scene` | | Focus the Scene dock |
| `:FileSystem` | | Focus the FileSystem dock |
| `:Inspector` | | Focus the Inspector |
| `:Output` | | Focus the Output panel |
| `:Script` | | Switch to the Script editor |

These take no arguments. To put one on a key, map it in `config.toml`:

```toml
[keys.normal]
F5 = ":run"
space = { e = ":FileSystem" }
```

---

## config.toml

GodotHelix reads one config file in
[Helix's remapping format](https://docs.helix-editor.com/remapping.html), plus
`[panel]` tables for Godot's docks and panels. With no file the defaults on
this page apply.

### Where it is read from

Exactly one file is read, the first that applies:

1. The file named by **Editor Settings > Plugins > GodotHelix > Mapping > Config
   File Path**, if that is set.
2. `res://.godot-helix.toml`, in the project root, committed with the
   project. **Security > Project Config** decides how much of it loads; see
   [Security](#security).
3. `user://godot-helix.toml`, in the project's user data folder, outside the
   project tree.

They do not layer: if `res://.godot-helix.toml` exists, the user file is not
read.

The file is read when the plugin starts and by `:config-reload`. Nothing
watches it, so after editing it, save it and run `:config-reload`.
`:config-new` writes an annotated example to `user://godot-helix.toml`; the
same example ships as `addons/godot_helix/.godot-helix.toml.example`.

A problem in the file costs only that entry. Each problem is printed to
Output as `GodotHelix config {path}: {problem}`, and the status bar shows the
first one and how many more there are.

### Keys

```toml
[keys.normal]
"C-s" = ":w"                                        # a `:` command line
"A-x" = ["extend_line_below", "delete_selection"]   # commands run in order
g = { q = ":wq" }                                   # add to the `g` menu
space = { e = ":FileSystem", r = ":run" }           # add to space mode
"C-c" = "no_op"                                     # turn a key off

[keys.select]
"C-c" = "toggle_comments"

[keys.insert]
j = { k = "normal_mode" }                           # `jk` leaves Insert mode
```

- The tables are `[keys.normal]`, `[keys.select]` and `[keys.insert]`.
- A value is a command name, a `:` command line (`":w"`, `":run"`,
  `":sort"`), a list of command names run in order, or a table, which makes
  the key a menu of its own keys.
- Entries merge into the defaults key by key, and menus merge too:
  `g = { q = ":wq" }` adds `gq` and keeps the rest of `g`. A key path can also
  be written with spaces: `"g q" = ":wq"`.
- Command names are the ones in the tables above. A few more exist without
  a default key: `goto_line_end_newline`, `insert_tab`, `no_op` and the
  `extend_*` commands listed under [Select mode](#select-mode). The full list
  is `COMMANDS` in `src/helix/keymap.rs`.
- A config's `[keys.normal]` is not copied into Select mode, as in Helix;
  bind the key in `[keys.select]` too if you want it there.
- `C-h`, `C-j`, `C-k` and `C-l` move focus between panels in Normal and
  Select mode. Binding one of them in `[keys.normal]` or `[keys.select]` takes
  it back for the editor; the panel binding then applies only outside the
  script editor.

### Panels

```toml
[panel."dock.filesystem"]
n = "godothelix.fs.create"
a = false
"C-r" = { action = "godothelix.fs.rename", flags = ["norepeat"] }

[panel.dock]
"C-d" = { action = "godothelix.item.next", params = { count = 10 } }
```

One table per [surface](#surfaces-and-why-deeper-wins); quote surface names
that contain a dot. The key is a key name, or several separated by spaces for
a sequence (`"d d"`). The value is an action id, `"native"`, a table with
`action` and optional `flags` and `params`, or `false` to remove a shipped
binding. See [Panel key bindings](#panel-key-bindings).

---

## Panel key bindings

Everything GodotHelix does **outside** the script editor is a table of
bindings you can read, change and remove: moving focus between panels
(`C-h/j/k/l`), navigating docks with `h/j/k/l`, the FileSystem file
operations (`a`/`d`/`r`/`y`/`R`), the debugger keys (`J`/`K`/`G`/`y`), and
the four completion popup keys (`C-n`/`C-p`/`C-y`/`C-e`; Enter, Tab and the
arrows are Godot's own popup keys, see
[The completion popup](#the-completion-popup)).

Those 26 bindings are not hardcoded. Internally each is a `panelmap` line:

```
panelmap   [<flag> ...] <surface> <lhs> <target> [key=value ...]
panelunmap <surface> <lhs>
```

The plugin writes these lines for its defaults, and every `[panel]` entry in
your `config.toml` becomes one:

| `config.toml` entry | Becomes |
|---------------------|---------|
| `[panel.dock]` `n = "godothelix.item.next"` | `panelmap dock n godothelix.item.next` |
| `[panel.dock]` `j = false` | `panelunmap dock j` |
| `[panel.dock]` `"C-r" = { action = "godothelix.fs.rename", flags = ["physical", "norepeat"] }` | `panelmap <physical> <norepeat> dock <C-r> godothelix.fs.rename` |
| `[panel.dock]` `"C-d" = { action = "godothelix.item.next", params = { count = 10 } }` | `panelmap dock <C-d> godothelix.item.next count=10` |
| `[panel."dock.filesystem"]` `"d d" = "godothelix.fs.delete"` | `panelmap dock.filesystem dd godothelix.fs.delete` |
| `[panel."dock.filesystem"]` `"C-h" = "native"` | `panelmap dock.filesystem <C-h> native` |

`:panelmap` prints bindings in the line form, which is also how rejections
name them.

With no `[panel]` tables, the shipped keyset is exactly what you get.

### Seeing what you have

| Command | What it prints |
|---------|----------------|
| `:panelmap` | Every live binding, grouped by surface, and every `[panel]` entry of your config that was **rejected**, with the reason |
| `:panelmap {keys}` | One key, resolved against the script editor in Normal mode, where you typed it: the focus chain that was sampled, the surface stack, which rule won and on which surface, which gate stopped it if none did, and whether the key is consumed. `{keys}` is written as in the line form: `<C-h>`, `j` |

Both print to the **Output** panel, not the status bar, since a resolution
trace is a dozen lines.

The `:` prompt belongs to the script editor, so you cannot type `:` in a
dock, and `:panelmap {keys}` answers for the script editor in Normal mode.
Because the completion popup cannot be open at that moment, the report also
prints a clearly labelled **counterfactual** section showing how the key
would resolve in Insert mode with the popup open, and names the Godot
shortcuts that decide a key no rule there claims. To check a key in a dock, a
panel, the Inspector or a viewport, run bare `:panelmap` and look the key up
under that place's surface. With the script editor floating in its own
window, the report samples the main window's focus instead. And it answers
for the key **as written**: a real keystroke on a non-QWERTY layout also
carries a US-QWERTY position that a written key cannot reconstruct, so a
`physical` rule may be reachable in practice without appearing in the trace.

A rejected entry costs that entry and nothing else. Rejections are numbered
by the entry's position among the file's `[panel]` entries, as
`{path}:{N}: {reason}`. They are also logged as warnings when **Log Level** is
`Warn` or above.

### Rebinding is remove + add

There is one binding per (surface, key). **Adding a key never removes the old
one**, so to move a binding, remove the old key and add the new one:

```toml
# Dock navigation on Colemak's home row instead of j/k.
[panel.dock]
j = false
k = false
n = { action = "godothelix.item.next", flags = ["physical"] }
e = { action = "godothelix.item.prev", flags = ["physical"] }
```

Without the two `false` entries, `j` and `k` would keep working alongside `n`
and `e`.

`false` and `"native"` are not the same thing. `false` removes the rule and
lets the search continue to the parent surface; `"native"` is a rule that ends
the search and gives the keystroke to Godot:

```toml
[panel."dock.filesystem"]
d = false          # d in the FileSystem dock no longer deletes
"C-h" = "native"   # Ctrl+H goes to Godot here instead of moving focus
```

### Surfaces, and why deeper wins

A **surface** is a named place in the editor UI. Surfaces form a tree, and a
keystroke is resolved by walking from the surface that has focus **up to the
root**, taking the first rule that matches.

| Surface | Parent | What has focus there |
|---------|--------|----------------------|
| `panel` | (root) | The root of everything below. Reached by the upward walk and never claimed directly; this is where cross-panel keys belong. |
| `dock` | `panel` | Any focusable `Tree`, `ItemList` or `RichTextLabel`: Scene tree, Output log, built-in docs. |
| `dock.filesystem` | `dock` | The FileSystem dock's tree or file list. |
| `dock.debugger` | `dock` | The Debugger panel's Stack Frames and Breakpoints trees. |
| `searchbox` | `panel` | A dock's filter `LineEdit`, beside a list, tree or log, whose Enter Godot gives no job of its own. Usually the box `/` jumps to. |
| `prompt` | `panel` | GodotHelix's own FileSystem create and rename prompt. |
| `editor.nav` | `panel` | The attached script editor in Normal or Select mode. |
| `editor.insert` | (root) | The attached script editor in Insert mode or with a prompt open. **Takes no bindings.** |
| `editor.completion` | (root) | An **overlay**: the script editor in Insert mode, joined per keystroke rather than by focus. Grants the `POPUP` capability while the completion popup is visible. |
| `foreign` | (root) | Somebody else's text input: a Project Settings field, an addon's editor, or a field beside a list whose Enter Godot handles (the Find and Replace bar, the docs page's Find bar, the FileSystem path field). **Takes no bindings.** |
| `unknown` | `panel` | A focused control none of the above claimed, such as the Inspector's sliders and buttons, or no focus owner at all. |

Because `dock.filesystem` is deeper than `dock`, one key can mean two things:

```toml
[panel.dock]
r = "godothelix.item.prev"

[panel."dock.filesystem"]
r = { action = "godothelix.fs.rename", flags = ["physical"] }
```

Four surfaces stop the walk, in two ways:

- `editor.insert` and `foreign` are **barriers**. Nothing is looked up there
  and no ancestor is consulted, which is why `C-h` still deletes a character
  in a Project Settings field and in Insert mode. Any binding on them is
  rejected.
- `searchbox` and `prompt` are **sealed**: bare keys stop there and reach the
  control's own input, so you can type in a filter box, while keys carrying
  Ctrl, Alt or Meta keep walking up to `panel`, which is how `C-h/j/k/l`
  still leave them.

Only the key **as typed** takes part in that walk. The US-QWERTY positional
fallback (the `physical` flag) is offered to every surface only after the
typed key has been offered to all of them.

### Targets

| Value | Meaning |
|-------|---------|
| `"godothelix.*"` | A registered action id, see [Actions](#actions). A typo is rejected at load, never a silently dead key. |
| `"native"` | Give this keystroke back to Godot at this surface and stop walking. |
| `false` | Remove the binding for this key on this surface. |

There is no shell form and no `:` command form, which is what makes `[panel]`
tables safe to read from a committed project config.

### Flags

`flags` is a list of names, each at most once.

| Flag | Effect | On `editor.completion` |
|------|--------|------------------------|
| `physical` | Also match the key's **US-QWERTY physical position**, when that differs from what was typed. | Inert: the surface refuses the positional probe |
| `void` | Consume the keystroke whether or not the action succeeded, and stop the walk. Without it, a declining action lets the key fall through. | Live |
| `norepeat` | Ignore auto-repeat while the key is held. | Live |
| `shift` | Also match the key with Shift held. Only meaningful for named keys (`ret`, `esc`, `up`...); `R` is already the shifted `r`. | Live |
| `nowait` | Fire at once even if the key also starts a longer sequence, instead of waiting **Timeout Length** for the rest. | Inert: sequences are refused there |

**Why the shipped defaults carry the flags they do:**

- The four `panel` chords are `physical`, `void` and `norepeat`.
  - Without `physical`, `C-h/j/k/l` stop working on non-QWERTY layouts: on
    Dvorak, Colemak or AZERTY the key in the QWERTY `j` position does not
    report `j`.
  - Without `void`, the chords leak to Godot at the edges of your layout:
    `godothelix.focus.left` declines when there is no panel to the left, and the
    key would reach Godot.
  - Without `norepeat`, holding `C-j` queues about twenty focus changes a
    second.
- The `dock` and `dock.filesystem` navigation and file keys are `physical`
  for the same layout reason. `ret` and `esc` on `dock` are not: named keys
  have no layout ambiguity.
- The two `searchbox` rules are `shift`, so Shift+Enter and Shift+Esc leave
  the filter box like the unshifted keys.

If you rebind one of these, carry the flags across; `:panelmap` prints every
rule with its flags.

### Parameters

`params` is a table of at most **4** entries, and values are **integers
only**. They are honoured on every surface.

| Parameter | Range | Meaning |
|-----------|-------|---------|
| `count` | `1` to `100` | Repeat the action this many times per keystroke |
| `replace` | `0` or `1` (default `0`) | On `godothelix.completion.confirm`: with `1`, also overwrite the rest of the word after the cursor, like Godot's Completion Replace |

```toml
# Bigger steps in any dock.
[panel.dock]
"C-d" = { action = "godothelix.item.next", params = { count = 10 } }
"C-u" = { action = "godothelix.item.prev", params = { count = 10 } }
```

An out-of-range `count` is rejected at load rather than clamped.

### Actions

29 actions. **Needs** is what the focused control must be able to do. If it
cannot, the rule is skipped and the keystroke keeps walking up.

| Action id | Default binding | Does | Needs |
|-----------|-----------------|------|-------|
| `godothelix.item.next` | `j` on `dock` | Move to the next item | a vertical cursor |
| `godothelix.item.prev` | `k` on `dock` | Move to the previous item | a vertical cursor |
| `godothelix.item.collapse` | `h` on `dock` | Collapse the current item | a hierarchy (`Tree`) |
| `godothelix.item.expand` | `l` on `dock` | Expand the current item | a hierarchy (`Tree`) |
| `godothelix.item.activate` | `ret` on `dock` | Open or activate the current item | activation (`Tree`, `ItemList`) |
| `godothelix.dock.search` | `/` on `dock` | Focus the dock's filter box | |
| `godothelix.focus.editor` | `esc` on `dock` | Return focus to the script editor | |
| `godothelix.focus.left` | `C-h` on `panel` | Move focus to the panel on the left | |
| `godothelix.focus.right` | `C-l` on `panel` | Move focus to the panel on the right | |
| `godothelix.focus.up` | `C-k` on `panel` | Move focus to the panel above | |
| `godothelix.focus.down` | `C-j` on `panel` | Move focus to the panel below | |
| `godothelix.focus.cycle_next` | (unbound, see below) | Cycle focus to the next panel | |
| `godothelix.focus.cycle_prev` | (unbound, see below) | Cycle focus to the previous panel | |
| `godothelix.search.accept` | `ret`, `esc` on `searchbox` | Leave the filter box, keeping the filter | a text field |
| `godothelix.fs.create` | `a` on `dock.filesystem` | Create a file or folder | the FileSystem dock |
| `godothelix.fs.delete` | `d` on `dock.filesystem` | Delete the selected path | the FileSystem dock |
| `godothelix.fs.rename` | `r` on `dock.filesystem` | Rename the selected path | the FileSystem dock |
| `godothelix.fs.yank_path` | `y` on `dock.filesystem` | Copy the selected path to the clipboard | the FileSystem dock |
| `godothelix.fs.refresh` | `R` on `dock.filesystem` | Rescan the filesystem | the FileSystem dock |
| `godothelix.debugger.frame_next` | `J` on `dock.debugger` | Select the next stack frame or breakpoint | a vertical cursor |
| `godothelix.debugger.frame_prev` | `K` on `dock.debugger` | Select the previous stack frame or breakpoint | a vertical cursor |
| `godothelix.debugger.frame_last` | `G` on `dock.debugger` | Select the deepest stack frame | a vertical cursor |
| `godothelix.debugger.yank_frame` | `y` on `dock.debugger` | Copy the selected row to the clipboard | a vertical cursor |
| `godothelix.completion.trigger` | (unbound: Ctrl+Space is Godot's Completion Query) | Open the completion popup | |
| `godothelix.completion.next` | `C-n` on `editor.completion` | Next candidate, opening the popup if closed | |
| `godothelix.completion.prev` | `C-p` on `editor.completion` | Previous candidate, opening the popup if closed | |
| `godothelix.completion.confirm` | `C-y` on `editor.completion` | Accept the highlighted candidate (`replace = 1` also overwrites the rest of the word) | a visible popup |
| `godothelix.completion.dismiss` | `C-e` on `editor.completion` | Close the popup, staying in Insert mode | a visible popup |
| `godothelix.completion.navigate` | (unbound: the arrows are Godot's) | Hand the key to the popup's own handling | a visible popup |

To bind Ctrl+Space yourself, write `"C-@"`: Godot reports Ctrl+Space as
Ctrl+`@`.

**Cycle focus ships unbound.** Inside the script editor `C-w w` already
cycles panels, and `C-w` cannot be a panel binding without breaking the `C-w`
menu in the editor. To cycle from a dock, bind it yourself:

```toml
[panel.panel]
"A-]" = { action = "godothelix.focus.cycle_next", flags = ["physical", "void", "norepeat"] }
"A-[" = { action = "godothelix.focus.cycle_prev", flags = ["physical", "void", "norepeat"] }
```

### Multi-key sequences

A key may be a sequence of up to 8 keys, written with spaces, but **only on
surfaces the script editor cannot reach**:

```toml
# Legal: dock.filesystem is never live while you edit a script.
[panel."dock.filesystem"]
d = false
"d d" = { action = "godothelix.fs.delete", flags = ["physical"] }
```

`panel` and every `editor.*` surface reject a sequence, and so does any
ancestor of an `editor.*` surface (`panel` is `editor.nav`'s parent). On those
surfaces a single key is refused too when it starts a Helix key sequence in
the editor: `g`, `space`, `C-w`, `m`, `z`, `[`, `f`, `"`, a digit and the
like. Taking such a key there would leave the key after it stranded.

A sequence reserves its first key on that surface: after the example above, a
bare `d` in the FileSystem dock waits **Timeout Length** for the second key.
`:panelmap` lists every reservation under its surface. Add `nowait` to a
shorter rule to opt it out of the wait.

### What gets rejected

`:panelmap` reports every rejection and names the offending part. Common ones:

| Entry | Rejected because |
|-------|------------------|
| `[panel.sidebar]` `j = "godothelix.item.next"` | no surface named `sidebar` |
| `[panel.Dock]` `j = ...` | surface ids are lowercase |
| `[panel.dock]` `j = "godothelix.item.nxt"` | no action named `godothelix.item.nxt` |
| `[panel.dock]` `j = "filesystem_dock/rename"` | not an action id and not `native` |
| `[panel."editor.insert"]` `"C-h" = ...` | `editor.insert` is a barrier and takes no bindings |
| `[panel.panel]` `"g d" = ...` | `panel` is reachable from the script editor, so its bindings must be a single key |
| `[panel.panel]` `g = ...` | `g` starts a key sequence in the editor |
| `[panel.dock]` `j = { action = "godothelix.item.next", params = { count = 0 } }` | `count` is outside `1..=100` |
| `[panel.dock]` `j = { action = "godothelix.item.next", flags = ["physicl"] }` | unknown flag |
| `[panel.dock]` `j = { action = "godothelix.item.next", repeat = 2 }` | unknown field (`action`, `flags`, `params`) |

---

## Settings

All settings are in **Editor > Editor Settings > Plugins > GodotHelix**. They are
per-user editor settings, stored in Godot's `editor_settings-*.tres`, not in
the project.

Indent settings (tabs or spaces, indent size) are Godot's: **Text Editor >
Behavior > Indent**. `>`, `<` and `C-c` follow them.

### General

| Setting | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| Enabled | `plugins/GodotHelix/enabled` | `bool` | `true` | Master switch for every project. When `false` the plugin handles no keys, draws no overlays and reads no config. To turn it off for one project only, disable it in that project's **Project Settings > Plugins**. |
| Log Level | `plugins/GodotHelix/log_level` | `enum` | `Off` | `Off`, `Error`, `Warn`, `Info`, `Debug`, `Trace`. See [DEBUGGING.md](DEBUGGING.md). |

### Editor

| Setting | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| Line Number Mode | `plugins/GodotHelix/editor/line_number_mode` | `enum` | `Hybrid` | `None`, `Absolute`, `Relative`, `Hybrid`. See [Line numbers](#line-numbers). |

### Cursor settings

| Setting | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| Enabled | `plugins/GodotHelix/cursor/enabled` | `bool` | `true` | The cursor overlay. Off, Godot's own caret is used. **Not** the master switch. |
| Lerp Speed | `plugins/GodotHelix/cursor/lerp_speed` | `float` | `25.0` | Glide speed, on a log-scaled slider from 1 to 500. Higher is snappier; 500 settles within one 60 Hz frame. |
| Underline Height | `plugins/GodotHelix/cursor/underline_height` | `float` | `4.0` | Kept from GodotVim; no GodotHelix mode draws an underline cursor. |
| Normal Mode Color | `plugins/GodotHelix/cursor/normal_mode_color` | `Color` | `#FFFFFF` | Cursor colour in Normal mode. |
| Insert Mode Color | `plugins/GodotHelix/cursor/insert_mode_color` | `Color` | `#55FF7F` | Cursor colour in Insert mode. |
| Visual Mode Color | `plugins/GodotHelix/cursor/visual_mode_color` | `Color` | `#FFB855` | Cursor colour in Select mode. |
| Command Mode Color | `plugins/GodotHelix/cursor/command_mode_color` | `Color` | `#FFFFFF` | Cursor colour while a prompt is open. |

Glide time to settle, in ms (`ln(2 * distance) / speed`):

| speed | one line (20 px) | half screen (500 px) | full screen (2000 px) |
|-------|-----|-----|-----|
| 1 | 3689 | 6908 | 8294 |
| 25 (default) | 148 | 276 | 332 |
| 100 | 37 | 69 | 83 |
| 500 | 7 | 14 | 17 |

The animation is exponential decay, so it is frame-rate independent.
Scrolling, folding and resizing move the cursor in the same frame, so it never
trails the text it sits on. Blink, line highlighting and beam width are
Godot's settings under `text_editor/appearance/caret/`.

### Mapping

| Setting | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| Timeoutlen | `plugins/GodotHelix/mapping/timeoutlen` | `int` | `1000` | How long a multi-key panel binding waits for its next key, in ms (100 to 5000). Keys in the script editor do not time out. |
| Config File Path | `plugins/GodotHelix/mapping/config_file_path` | `string` | `""` | A `config.toml` to read instead of the project's or the user's. Empty: `res://.godot-helix.toml`, else `user://godot-helix.toml`. |

### Input

| Setting | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| Passthrough Keys | `plugins/GodotHelix/input/passthrough_keys` | `string` | `""` | Comma-separated keys the script editor hands to Godot in every mode, in angle-bracket notation (`<C-v>,<C-a>`). Docks never check it. |
| Back As Escape | `plugins/GodotHelix/input/back_as_escape` | `bool` | `true` | Android only, and listed only there: in the script editor the Back key and the back gesture act as Esc. |

### Security settings

| Setting | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| Shell Execution | `plugins/GodotHelix/security/shell_execution` | `enum` | `Disabled` | `Disabled` or `Enabled`: allow `\|`, `A-\|`, `!`, `A-!`, `$` and `:sh`. |
| File Access Scope | `plugins/GodotHelix/security/file_access_scope` | `enum` | `ProjectOnly` | `ProjectOnly` or `Unrestricted`: where `:w {path}` and `:open` may reach. |
| Project Config | `plugins/GodotHelix/security/project_config` | `enum` | `Sandbox` | `Disabled`, `Sandbox`, `Trusted`: how much of `res://.godot-helix.toml` loads. |

A project cannot change these three or Config File Path: see
[Security](#security).

### Status bar colours

| Setting | Key | Type | Default | Description |
|---------|-----|------|---------|-------------|
| Normal BG | `plugins/GodotHelix/status_bar/normal_bg` | `Color` | `rgb(0.5, 0.6, 0.8)` | Background in Normal mode |
| Insert BG | `plugins/GodotHelix/status_bar/insert_bg` | `Color` | `rgb(0.6, 0.8, 0.5)` | Background in Insert mode |
| Visual BG | `plugins/GodotHelix/status_bar/visual_bg` | `Color` | `rgb(0.8, 0.5, 0.5)` | Background in Select mode |
| Command BG | `plugins/GodotHelix/status_bar/command_bg` | `Color` | `rgb(0.157, 0.173, 0.204)` | Background while a prompt is open |
| Recording BG | `plugins/GodotHelix/status_bar/recording_bg` | `Color` | `rgb(0.9, 0.2, 0.2)` | Background while recording a macro |
| Text FG | `plugins/GodotHelix/status_bar/text_fg` | `Color` | `#FFFFFF` | Text colour |
| Error FG | `plugins/GodotHelix/status_bar/error_fg` | `Color` | `rgb(1.0, 0.3, 0.3)` | Colour of error messages |

---

## Security

GodotHelix is a native extension, so it ships restrictive:

- **Shell execution is disabled.** `|`, `A-|`, `!`, `A-!`, `$` and `:sh` show
  "Shell commands are off: turn on Shell Execution in the plugin's Editor
  Settings" until you set **Shell Execution** to `Enabled`.
- **File access is scoped to the project.** `:w {path}`, `:open` and `:edit`
  accept only `res://` and `user://` paths until you set **File Access Scope**
  to `Unrestricted`. Under `ProjectOnly` a path with a `..` or `.` segment, a
  `%`, a backslash or a NUL byte is refused too.
- **Project overrides are ignored.** Godot lets a project override Editor
  Settings (`[editor_overrides]` in `project.godot`, which **Override for
  Project** in the Editor Settings dialog writes). For Shell Execution, File
  Access Scope, Project Config and Config File Path, GodotHelix reads only your
  own value, so a committed project cannot turn on the shell, widen file
  access, trust its own config or point Config File Path at a file of its
  choosing. Output shows one warning when a project overrides one of them.
- **A project's config is sandboxed.** **Project Config** governs
  `res://.godot-helix.toml`:
  - `Disabled`: the file is not read.
  - `Sandbox` (default): it loads, except that remaps to `:` command lines are
    dropped and reported (`` `:run` skipped: this project's config is
    sandboxed ``), since those can run the game, save files or reach the
    shell. Its `[panel]` bindings are dropped too, since they can run dock
    actions such as deleting files. Remaps to command names load.
  - `Trusted`: everything loads.

  The file named by Config File Path and `user://godot-helix.toml` are yours
  and always load in full.
- **Panel tables are a closed vocabulary.** A `[panel]` value can only name a
  registered `godothelix.*` action, `native`, or remove a binding, with integer
  parameters; there is no shell or `:` form. A project config's `[panel]`
  bindings load only under `Trusted`.

---

## Status bar

A floating overlay at the bottom right of the editor shows, in this order of
priority:

- an open prompt, with its label and cursor: `:w`, `search:foo`, `select:`,
  `split:`, `keep:`, `remove:`, `pipe:`, `pipe-to:`, `insert-output:`,
  `append-output:`, `keep-pipe:`, `rsearch:`;
- a message or error, such as `yanked 2 selections to register "` or
  `Pattern not found: foo`;
- `recording @q NOR` while a macro records, with a pulsing background;
- the mode with the keys typed so far: `NOR  g`, `NOR  "a`, `NOR  3`,
  `NOR  m i`;
- otherwise the mode: `NOR`, `INS` or `SEL`, followed by `(3 cursors)` when
  there are several selections.

The colours are [settings](#status-bar-colours).

---

## Line numbers

The **Line Number Mode** setting picks how the number column counts. Only the
numbers change: the breakpoint, fold and signal-connection gutters are Godot's
in every mode.

- **Hybrid** (default): the current line shows its line number, the others
  their distance from it
- **Relative**: every line shows its distance from the cursor line, which
  shows `0`
- **Absolute**: Godot's own line numbers, untouched
- **None**: no line numbers

In Relative and Hybrid a closed fold counts as one line, as it does for `j`
and `k`, so the number beside a line is the count that reaches it. The rest
follows Godot: **Text Editor > Appearance > Gutters > Show Line Numbers**
decides whether the column is there, and its width, zero padding, minimum
digit count and per-line colours are Godot's. Clicking a number selects that
line, as in Godot.

---

## Cursor

The cursor overlay is drawn over Godot's caret with a GLSL difference-blend
shader, so it stays readable on any theme:

- a **block** on the primary selection's cursor in Normal and Select mode
- a blinking **beam** in Insert mode and while a prompt is open
- a smooth glide between positions (see **Lerp Speed**)
- a colour per mode (see [Cursor settings](#cursor-settings))

Godot draws the selections themselves.
